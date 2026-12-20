use super::DefinitionCache;
use super::DefinitionMatch;
use super::FilesDefinitionsReport;
use super::FilesDefinitionsRequest;
use super::FilesListOperation;
use super::OperationError as Error;
use crate::domain::BlobId;
use crate::domain::ChangedFile;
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
                side: scope.pinned_side().unwrap_or_default(),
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
        let full_tree = !session.source.changed_paths_only();
        if request.scope.pinned_side().is_some() && !full_tree {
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
        let side = request.side;
        let scope = request.scope;
        let changes = if let Some(path) = &request.path {
            if Self::language(path).is_none() {
                return Err(Error::invalid(
                    "Choose a Java, Rust, JavaScript or TypeScript source file.",
                ));
            }
            match reader.changed_entry_on(&session.comparison, path, side)? {
                Some(file) => vec![file],
                None if full_tree && scope != DefinitionScope::Changed => Vec::new(),
                None => return Err(Error::missing("changed file", path)),
            }
        } else {
            reader.changed_entries(&session.comparison)?
        };
        let excluded: BTreeSet<_> = changes
            .iter()
            .filter_map(|file| file.path_on(side))
            .filter(|p| {
                full_tree && scope != DefinitionScope::Changed && Self::language(p).is_some()
            })
            .cloned()
            .collect();
        let searched = FilesListOperation::map_files(&reader, changes, |reader, file| {
            Self::changed_source(reader, &file, &request)
        })?;
        let mut report = FilesDefinitionsReport {
            session_id: request.session_id,
            session_revision: session.revision,
            comparison: session.comparison,
            symbol: request.symbol,
            path: request.path,
            scope,
            side,
            files_searched: searched.iter().flatten().count(),
            searched_unchanged: false,
            skipped_unchanged: 0,
            recommendation: None,
            total_count: 0,
            outline_query: None,
            definitions: searched.into_iter().flatten().flatten().collect(),
            provenance: StateProvenance::Saved,
        };
        if full_tree
            && scope != DefinitionScope::Changed
            && (scope.pinned_side().is_some() || report.definitions.is_empty())
            && (report.path.is_none() || excluded.is_empty())
        {
            Self::search_unchanged(&reader, &mut report, &excluded, cache.as_deref_mut())?;
        }
        // A base path can sort differently after a rename. Preserve source
        // order for declarations in the same file.
        report.definitions.sort_by(|a, b| a.path.cmp(&b.path));
        report.total_count = report.definitions.len();
        if let Some(cache) = cache {
            cache.remember(&report);
        }
        Ok(report)
    }

    fn changed_source(
        reader: &GitReviewReader,
        file: &ChangedFile,
        request: &FilesDefinitionsRequest,
    ) -> Result<Option<Vec<DefinitionMatch>>, Error> {
        let side = request.side;
        let unavailable = || {
            if request.path.is_some() {
                return Err(Error::invalid(
                    "The selected file has no readable UTF-8 text on this side.",
                ));
            }
            Ok(None)
        };
        let Some(source_path) = file.path_on(side) else {
            return unavailable();
        };
        let Some(language) = Self::language(source_path) else {
            return Ok(None);
        };
        let LoadedBlobContent::Utf8Text { blob_id, text } = reader.load_content(file, side)? else {
            return unavailable();
        };
        Self::matches(
            language,
            &text,
            request.symbol.as_deref(),
            source_path,
            &blob_id,
            false,
        )
        .map(Some)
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
