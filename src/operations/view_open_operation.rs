use super::FilesListOperation;
use super::OperationError;
use super::ViewOpenRequest;
use super::ViewShowReport;
use crate::domain::ChangedFile;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::store::CURRENT_SCHEMA_VERSION;
use crate::store::SessionStore;
use crate::store::StoredView;
use crate::store::ViewSplitRatios;
use chrono::Utc;

#[derive(Debug)]
pub struct ViewOpenOperation;
impl ViewOpenOperation {
    pub(super) fn initial(
        session_id: SessionId,
        view_id: ViewId,
        first: Option<&ChangedFile>,
    ) -> StoredView {
        let selected_file = first.map(|file| file.path.clone());
        let render_mode = if selected_file
            .as_ref()
            .is_some_and(RepoRelativePath::is_markdown)
        {
            RenderMode::RenderedMarkdown
        } else {
            RenderMode::PlainSource
        };
        StoredView {
            schema_version: CURRENT_SCHEMA_VERSION,
            session_id,
            view_id,
            revision: Revision::INITIAL,
            updated_at: Utc::now().to_rfc3339(),
            explorer_visible: true,
            drafts_visible: false,
            expanded_dirs: selected_file
                .as_ref()
                .map_or_else(Vec::new, RepoRelativePath::parent_dirs),
            open_tabs: selected_file.iter().cloned().collect(),
            selected_file,
            render_mode,
            scroll_anchor: None,
            split_ratios: ViewSplitRatios::default(),
        }
    }

    /// # Errors
    /// Propagates session, Git and view creation failures.
    pub fn execute(
        store: &SessionStore,
        request: ViewOpenRequest,
    ) -> Result<ViewShowReport, OperationError> {
        let session = store.load_session(&request.session_id)?;
        let (_, files) = FilesListOperation::changes(&session)?;
        let view = Self::initial(request.session_id, request.view_id, files.first());
        store.create_view(&view)?;
        Ok(ViewShowReport::saved(session.revision, view))
    }
}
