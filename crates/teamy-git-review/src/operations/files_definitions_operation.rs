use super::DefinitionCache;
use super::DefinitionMatch;
use super::FilesDefinitionsReport;
use super::FilesDefinitionsRequest;
use super::FilesListOperation;
use super::OperationError as Error;
use crate::domain::BlobId;
use crate::domain::DefinitionScope;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::git_review::GitReviewReader;
use crate::git_review::LoadedBlobContent;
use crate::store::SessionStore;
use std::collections::BTreeSet;
use teamy_git_symbols::JavaTemplate;
use teamy_git_symbols::SourceLanguage;

#[derive(Debug)]
pub struct FilesDefinitionsOperation;

impl FilesDefinitionsOperation {
    /// Try changed declarations first, then the immutable head when available.
    ///
    /// # Errors
    /// Returns validation, snapshot or grammar errors.
    pub fn execute(
        store: &SessionStore,
        session_id: SessionId,
        symbol: Option<String>,
        path: Option<RepoRelativePath>,
    ) -> Result<FilesDefinitionsReport, Error> {
        Self::search(store, session_id, symbol, path, DefinitionScope::Auto)
    }

    /// Search only committed, regular UTF-8 files. Never consult the checkout,
    /// a project configuration, a language server or an unpinned remote.
    ///
    /// # Errors
    /// Rejects invalid queries and incomplete or excessively large snapshots.
    pub fn search(
        store: &SessionStore,
        session_id: SessionId,
        symbol: Option<String>,
        path: Option<RepoRelativePath>,
        scope: DefinitionScope,
    ) -> Result<FilesDefinitionsReport, Error> {
        Self::lookup(
            store,
            FilesDefinitionsRequest {
                session_id,
                symbol,
                path,
                scope,
            },
            None,
        )
    }

    /// Load the session and open its source before consulting a live reader's cache.
    ///
    /// # Errors
    /// Returns the same validation, snapshot and grammar errors as a standalone search.
    #[tracing::instrument(
        name = "find_definitions",
        level = "info",
        skip_all,
        fields(reused_result = false)
    )]
    pub fn lookup(
        store: &SessionStore,
        request: FilesDefinitionsRequest,
        mut cache: Option<&mut DefinitionCache>,
    ) -> Result<FilesDefinitionsReport, Error> {
        request.validate()?;
        let session = store.load_session(&request.session_id)?;
        let full_head = !session.source.changed_paths_only();
        if request.scope == DefinitionScope::Head && !full_head {
            return Err(Error::invalid(
                "This snapshot contains only changed paths. Use --scope changed or open a Git review.",
            ));
        }
        let reader = GitReviewReader::open_source(&session.source)?;
        if let Some(reused) = cache
            .as_deref_mut()
            .and_then(|c| c.lookup(&request, &session, &reader))
        {
            return Ok(reused);
        }
        let FilesDefinitionsRequest {
            session_id,
            symbol,
            path,
            scope,
        } = request;
        let changes = if let Some(path) = &path {
            if Self::language(path).is_none() {
                return Err(Error::invalid(
                    "Choose a Java, Rust, JavaScript or TypeScript source file.",
                ));
            }
            match reader.changed_entry(&session.comparison, path)? {
                Some(file) => vec![file],
                None if full_head && scope != DefinitionScope::Changed => Vec::new(),
                None => return Err(Error::missing("changed file", path)),
            }
        } else {
            reader.changed_entries(&session.comparison)?
        };
        let excluded: BTreeSet<_> = changes
            .iter()
            .filter(|file| {
                full_head
                    && scope != DefinitionScope::Changed
                    && Self::language(&file.path).is_some()
            })
            .map(|file| file.path.clone())
            .collect();
        let searched = FilesListOperation::map_files(&reader, changes, |reader, file| {
            let Some(language) = Self::language(&file.path) else {
                return Ok(None);
            };
            let LoadedBlobContent::Utf8Text { blob_id, text } = reader.load_head_content(&file)?
            else {
                if path.is_some() {
                    return Err(Error::invalid(
                        "The selected file has no readable UTF-8 head text.",
                    ));
                }
                return Ok(None);
            };
            Self::matches(
                language,
                &text,
                symbol.as_deref(),
                &file.path,
                &blob_id,
                false,
            )
            .map(Some)
        })?;
        let mut report = FilesDefinitionsReport {
            session_id,
            session_revision: session.revision,
            comparison: session.comparison,
            symbol,
            path,
            scope,
            files_searched: searched.iter().flatten().count(),
            searched_unchanged: false,
            skipped_unchanged: 0,
            recommendation: None,
            total_count: 0,
            outline_query: None,
            definitions: searched.into_iter().flatten().flatten().collect(),
            provenance: StateProvenance::Saved,
        };
        if full_head
            && scope != DefinitionScope::Changed
            && (scope == DefinitionScope::Head || report.definitions.is_empty())
            && (report.path.is_none() || excluded.is_empty())
        {
            Self::search_unchanged(&reader, &mut report, &excluded, cache.as_deref_mut())?;
        }
        report.total_count = report.definitions.len();
        if let Some(cache) = cache {
            cache.remember(&report);
        }
        Ok(report)
    }

    pub(super) fn language(path: &RepoRelativePath) -> Option<SourceLanguage> {
        path.extension()
            .and_then(SourceLanguage::for_extension)
            .filter(|lang| lang.has_declarations())
    }

    pub(super) fn matches(
        language: SourceLanguage,
        text: &str,
        symbol: Option<&str>,
        path: &RepoRelativePath,
        blob_id: &BlobId,
        unchanged: bool,
    ) -> Result<Vec<DefinitionMatch>, Error> {
        if symbol.is_some_and(|needle| !text.contains(needle)) {
            return Ok(Vec::new());
        }
        let template = (language == SourceLanguage::Java)
            .then(|| JavaTemplate::scan(path.as_str(), text))
            .flatten();
        let declarations = match &template {
            Some(plan) => plan.declarations(symbol),
            None => language.declarations(text, symbol),
        }
        .map_err(Error::invalid)?;
        Ok(declarations
            .into_iter()
            .map(|declaration| DefinitionMatch {
                path: path.clone(),
                blob_id: blob_id.clone(),
                unchanged,
                template: template.is_some(),
                declaration,
            })
            .collect())
    }
}
