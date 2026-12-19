use super::FilesDiffOperation;
use super::FilesLinksReport;
use super::FilesListOperation;
use super::OperationError;
use crate::document::DocumentContentState;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::store::SessionStore;
use crate::store::StoredSession;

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
        let doc = FilesDiffOperation::document(&reader, file, RenderMode::RenderedMarkdown, false)?;
        if let DocumentContentState::NonAnchorable { reason, .. } = doc.state {
            return Err(OperationError::invalid(format!(
                "cannot read Markdown on head ({reason:?})"
            )));
        }
        Ok(FilesLinksReport {
            session_id: session.session_id.clone(),
            session_revision: session.revision,
            path: doc.path,
            head_blob_id: doc
                .blob_id
                .ok_or_else(|| OperationError::missing("head blob", path))?,
            headings: doc.navigation.headings,
            links: doc.navigation.links,
            links_truncated: doc.navigation.links_truncated,
            provenance: StateProvenance::Saved,
        })
    }
}
