//! Group identical pinned sources for I/O. File limits, counts, navigation
//! and template recognition still refer to individual repository paths.
use super::DefinitionCache;
use super::DefinitionMatch;
use super::FilesDefinitionsOperation;
use super::FilesDefinitionsReport;
use super::FilesPreviewOperation;
use super::OperationError as Error;
use super::parallel_files::read_in_order;
use crate::domain::BlobId;
use crate::domain::PathQuery;
use crate::domain::RepoRelativePath;
use crate::git_review::GitReviewReader;
use std::collections::BTreeSet;
use std::collections::HashMap;
use std::str;
use std::sync::Arc;
use teamy_git_symbols::JavaTemplate;
use teamy_git_symbols::SourceLanguage;
use tracing::Span;

// Reject an over-budget search as a whole. A partial result could otherwise
// look like a unique definition and automatically navigate to the wrong file.
const MAX_ENTRIES: usize = 100_000;
const MAX_SOURCE_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Debug)]
pub(super) struct SourceBlob {
    id: BlobId,
    bytes: u64,
    paths: Vec<RepoRelativePath>,
}

struct SearchResult {
    paths: usize,
    matches: Option<Vec<DefinitionMatch>>,
}

impl SourceBlob {
    pub(super) fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.id.as_str().len()
            + self.paths.capacity() * size_of::<RepoRelativePath>()
            + self.paths.iter().map(|p| p.as_str().len()).sum::<usize>()
    }

    fn search(
        &self,
        reader: &GitReviewReader,
        symbol: Option<&str>,
    ) -> Result<SearchResult, Error> {
        let mut result = SearchResult {
            paths: self.paths.len(),
            matches: None,
        };
        if self.bytes > FilesPreviewOperation::MAX_BYTES {
            return Ok(result);
        }
        let data = reader.read_blob_bytes(&self.id)?;
        let Ok(text) = str::from_utf8(&data) else {
            return Ok(result);
        };
        if data.contains(&0) || text.lines().count() > FilesPreviewOperation::MAX_LINES {
            return Ok(result);
        }
        result.matches = Some(self.match_paths(text, symbol)?);
        Ok(result)
    }

    fn match_paths(&self, text: &str, symbol: Option<&str>) -> Result<Vec<DefinitionMatch>, Error> {
        if symbol.is_some_and(|name| !text.contains(name)) {
            return Ok(Vec::new());
        }
        // One blob can be regular Java under one path, template Java under
        // another, or even a different language. Only share like parses.
        let mut parsed: Vec<(_, Vec<DefinitionMatch>)> = Vec::new();
        let mut results = Vec::new();
        for path in &self.paths {
            let lang = FilesDefinitionsOperation::language(path)
                .ok_or_else(|| Error::invalid("Unsupported source type."))?;
            let template_dir =
                lang == SourceLanguage::Java && JavaTemplate::in_template_directory(path.as_str());
            let key = (lang, template_dir);
            if let Some((_, hits)) = parsed.iter().find(|(syntax, _)| *syntax == key) {
                results.extend(hits.iter().map(|hit| DefinitionMatch {
                    path: path.clone(),
                    declaration: hit.declaration.clone(),
                    blob_id: self.id.clone(),
                    template: hit.template,
                    unchanged: true,
                }));
            } else {
                let hits =
                    FilesDefinitionsOperation::matches(lang, text, symbol, path, &self.id, true)?;
                parsed.push((key, hits));
            }
        }
        results.extend(parsed.into_iter().flat_map(|(_, hits)| hits));
        Ok(results)
    }
}

impl FilesDefinitionsOperation {
    #[tracing::instrument(
        name = "list_definition_sources",
        level = "info",
        skip_all,
        fields(paths, blobs, source_bytes, unique_bytes)
    )]
    fn list_sources(
        reader: &GitReviewReader,
        report: &FilesDefinitionsReport,
        changed: &BTreeSet<RepoRelativePath>,
    ) -> Result<Vec<SourceBlob>, Error> {
        let head = &report.comparison.head;
        if let Some(path) = &report.path {
            let (id, bytes) = reader
                .pinned_blob(head, path)?
                .ok_or_else(|| Error::missing("file at the pinned head", path))?;
            return Ok(vec![SourceBlob {
                id,
                bytes,
                paths: vec![path.clone()],
            }]);
        }
        let listing = reader.list_pinned(head, None, PathQuery::new(""), true, 0, MAX_ENTRIES)?;
        if listing.count > MAX_ENTRIES {
            return Err(Error::invalid(
                "Head has more than 100,000 files. Search a single --path or use --scope changed.",
            ));
        }
        let mut indices = HashMap::new();
        let mut sources: Vec<SourceBlob> = Vec::new();
        let mut total = 0;
        let mut unique = 0;
        let mut paths = 0_usize;
        for entry in listing.entries {
            if Self::language(&entry.path).is_none() || changed.contains(&entry.path) {
                continue;
            }
            let index = if let Some(&index) = indices.get(&entry.object_id) {
                index
            } else {
                let (id, bytes) = reader.listed_blob(&entry.object_id)?;
                let index = sources.len();
                indices.insert(entry.object_id, index);
                if bytes <= FilesPreviewOperation::MAX_BYTES {
                    unique += bytes;
                }
                sources.push(SourceBlob {
                    id,
                    bytes,
                    paths: Vec::new(),
                });
                index
            };
            let source = &mut sources[index];
            if source.bytes <= FilesPreviewOperation::MAX_BYTES {
                total += source.bytes;
                if total > MAX_SOURCE_BYTES {
                    return Err(Error::invalid(
                        "Unchanged sources exceed 128 MiB. Search a single --path or use --scope changed.",
                    ));
                }
            }
            source.paths.push(entry.path);
            paths += 1;
        }
        Span::current()
            .record("paths", paths)
            .record("blobs", sources.len())
            .record("source_bytes", total)
            .record("unique_bytes", unique);
        Ok(sources)
    }

    #[tracing::instrument(
        name = "unchanged_definitions",
        level = "info",
        skip_all,
        fields(reused_inventory = false)
    )]
    pub(super) fn search_unchanged(
        reader: &GitReviewReader,
        report: &mut FilesDefinitionsReport,
        changed: &BTreeSet<RepoRelativePath>,
        cache: Option<&mut DefinitionCache>,
    ) -> Result<(), Error> {
        let sources: Arc<[SourceBlob]> =
            if let Some(cache) = cache.filter(|_| report.path.is_none()) {
                if let Some(sources) = cache.sources() {
                    Span::current().record("reused_inventory", true);
                    sources
                } else {
                    let sources = Self::list_sources(reader, report, changed)?.into();
                    cache.remember_sources(&sources);
                    sources
                }
            } else {
                Self::list_sources(reader, report, changed)?.into()
            };
        let searched = read_in_order(reader, sources.iter().collect(), 64, |reader, source| {
            source.search(reader, report.symbol.as_deref())
        })?;
        report.searched_unchanged = true;
        for result in searched {
            if let Some(matches) = result.matches {
                report.files_searched += result.paths;
                report.definitions.extend(matches);
            } else if report.path.is_some() {
                return Err(Error::invalid(
                    "Choose a regular UTF-8 head file within the 2 MiB and 100,000 line preview limits.",
                ));
            } else {
                report.skipped_unchanged += result.paths;
            }
        }
        report.definitions.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(())
    }
}
