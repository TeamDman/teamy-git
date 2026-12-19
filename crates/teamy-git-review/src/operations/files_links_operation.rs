use super::FilesLinksReport;
use super::FilesListOperation;
use super::LinkValidator;
use super::OperationError;
use crate::document::ReviewDocument;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::git_review::LoadedBlobContent;
use crate::store::SessionStore;
use crate::store::StoredSession;
use std::path::Path;

#[derive(Debug)]
pub struct FilesLinksOperation;

impl FilesLinksOperation {
    /// # Errors
    /// Requires a readable Markdown file on the head side of the saved comparison.
    pub fn execute(
        store: &SessionStore,
        session_id: &SessionId,
        path: &RepoRelativePath,
    ) -> Result<FilesLinksReport, OperationError> {
        Self::in_session(&store.load_session(session_id)?, path)
    }

    /// Resolve local paths and code citations once per commit and target.
    /// Non-local addresses are left unchecked. The checkout is never consulted.
    ///
    /// # Errors
    /// Fails if the session, Markdown source or explicit repository cannot be opened.
    pub fn check(
        store: &SessionStore,
        session_id: &SessionId,
        path: &RepoRelativePath,
        repo: Option<&Path>,
    ) -> Result<FilesLinksReport, OperationError> {
        let session = store.load_session(session_id)?;
        let mut report = Self::in_session(&session, path)?;
        report.validation = Some(LinkValidator::check(store, &session, &report.links, repo)?);
        Ok(report)
    }

    pub(super) fn in_session(
        session: &StoredSession,
        path: &RepoRelativePath,
    ) -> Result<FilesLinksReport, OperationError> {
        if !path.is_markdown() {
            return Err(OperationError::invalid(
                "choose a Markdown file (.md or .markdown)",
            ));
        }
        let (reader, file) = FilesListOperation::change(session, path)?;
        let (head_blob_id, source) = match reader.load_head_content(&file)? {
            LoadedBlobContent::Utf8Text { blob_id, text } => (blob_id, text),
            LoadedBlobContent::NonAnchorable { reason, .. } => {
                return Err(OperationError::invalid(format!(
                    "cannot read Markdown on head ({reason:?})"
                )));
            }
        };
        let navigation = ReviewDocument::markdown_navigation(path, &source);
        Ok(FilesLinksReport {
            session_id: session.session_id.clone(),
            session_revision: session.revision,
            path: file.path,
            head_blob_id,
            headings: navigation.headings,
            links: navigation.links,
            links_truncated: navigation.links_truncated,
            validation: None,
            provenance: StateProvenance::Saved,
        })
    }
}
