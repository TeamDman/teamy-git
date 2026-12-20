//! Widen an exact lookup to the rest of the pinned head, within the same
//! size and format limits as the preview that will display each result.
use super::FilesDefinitionsOperation;
use super::FilesDefinitionsReport;
use super::FilesPreviewOperation;
use super::OperationError as Error;
use super::parallel_files::read_in_order;
use crate::domain::PathQuery;
use crate::domain::RepoRelativePath;
use crate::git_review::GitReviewReader;
use std::collections::BTreeSet;
use std::str;

// Reject an over-budget search as a whole. A partial result could otherwise
// look like a unique definition and automatically navigate to the wrong file.
const MAX_ENTRIES: usize = 100_000;
const MAX_SOURCE_BYTES: u64 = 128 * 1024 * 1024;

impl FilesDefinitionsOperation {
    #[tracing::instrument(name = "unchanged_definitions", level = "info", skip_all)]
    pub(super) fn search_unchanged(
        reader: &GitReviewReader,
        report: &mut FilesDefinitionsReport,
        changed: &BTreeSet<RepoRelativePath>,
    ) -> Result<(), Error> {
        let head = &report.comparison.head;
        let files = if let Some(path) = &report.path {
            let (id, bytes) = reader
                .pinned_blob(head, path)?
                .ok_or_else(|| Error::missing("file at the pinned head", path))?;
            vec![(path.clone(), id, bytes)]
        } else {
            let listing =
                reader.list_pinned(head, None, PathQuery::new(""), true, 0, MAX_ENTRIES)?;
            if listing.count > MAX_ENTRIES {
                return Err(Error::invalid(
                    "Head has more than 100,000 files. Search a single --path or use --scope changed.",
                ));
            }
            let mut files = Vec::new();
            for entry in listing.entries {
                if Self::language(&entry.path).is_some() && !changed.contains(&entry.path) {
                    let (id, bytes) = reader.listed_blob(&entry.object_id)?;
                    files.push((entry.path, id, bytes));
                }
            }
            files
        };
        let total: u64 = files
            .iter()
            .map(|(_, _, size)| *size)
            .filter(|&size| size <= FilesPreviewOperation::MAX_BYTES)
            .sum();
        if total > MAX_SOURCE_BYTES {
            return Err(Error::invalid(
                "Unchanged sources exceed 128 MiB. Search a single --path or use --scope changed.",
            ));
        }
        let searched = read_in_order(reader, files, 64, |reader, (path, id, bytes)| {
            if bytes > FilesPreviewOperation::MAX_BYTES {
                return Ok(None);
            }
            let data = reader.read_blob_bytes(&id)?;
            let Ok(text) = str::from_utf8(&data) else {
                return Ok(None);
            };
            if data.contains(&0) || text.lines().count() > FilesPreviewOperation::MAX_LINES {
                return Ok(None);
            }
            let language =
                Self::language(&path).ok_or_else(|| Error::invalid("Unsupported source type."))?;
            Self::matches(language, text, report.symbol.as_deref(), &path, &id, true).map(Some)
        })?;
        report.searched_unchanged = true;
        for result in searched {
            if let Some(matches) = result {
                report.files_searched += 1;
                report.definitions.extend(matches);
            } else if report.path.is_some() {
                return Err(Error::invalid(
                    "Choose a regular UTF-8 head file within the 2 MiB and 100,000 line preview limits.",
                ));
            } else {
                report.skipped_unchanged += 1;
            }
        }
        report.definitions.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(())
    }
}
