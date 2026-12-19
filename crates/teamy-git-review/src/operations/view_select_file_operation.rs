use super::ChangedFileReport;
use super::FilesListOperation;
use super::OperationError;
use super::SessionShowReport;
use super::ViewSelectFileRequest;
use super::ViewShowReport;
use crate::domain::RenderMode;
use crate::domain::Revision;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct ViewSelectFileOperation;
impl ViewSelectFileOperation {
    /// # Errors
    /// Rejects unavailable state, revision conflicts and failed view writes.
    pub fn execute(
        store: &SessionStore,
        request: ViewSelectFileRequest,
    ) -> Result<ViewShowReport, OperationError> {
        let session = store.load_session(&request.session_id)?;
        let (_, files) = FilesListOperation::changes(&session)?;
        if !files.iter().any(|file| file.path == request.path) {
            return Err(OperationError::missing("changed file", request.path));
        }
        Self::save(store, request, session.revision, None)
    }
    /// A live review already owns the full change list for one immutable
    /// comparison. Check the saved pins before reusing its membership.
    /// # Errors
    /// Rejects a stale comparison, unlisted path or view revision conflict.
    pub fn select_listed(
        store: &SessionStore,
        request: ViewSelectFileRequest,
        loaded: &SessionShowReport,
        files: &[ChangedFileReport],
        mode: Option<RenderMode>,
    ) -> Result<ViewShowReport, OperationError> {
        let session = store.load_session(&request.session_id)?;
        if session.session_id != loaded.session_id
            || session.source != loaded.source
            || session.comparison != loaded.comparison
        {
            return Err(OperationError::invalid(
                "The comparison changed. Reload the review before selecting a file.",
            ));
        }
        if !files.iter().any(|file| file.path == request.path) {
            return Err(OperationError::missing("changed file", request.path));
        }
        Self::save(store, request, session.revision, mode)
    }

    fn save(
        store: &SessionStore,
        request: ViewSelectFileRequest,
        session_revision: Revision,
        mode: Option<RenderMode>,
    ) -> Result<ViewShowReport, OperationError> {
        let (view, ()) = store.mutate_view(
            &request.session_id,
            &request.view_id,
            request.expected_revision,
            |view| {
                if let Some(mode) = mode {
                    view.render_mode = mode;
                }
                if view.selected_file.as_ref() != Some(&request.path) {
                    view.scroll_anchor = None;
                }
                for dir in request.path.parent_dirs() {
                    if !view.expanded_dirs.contains(&dir) {
                        view.expanded_dirs.push(dir);
                    }
                }
                view.expanded_dirs.sort();
                view.expanded_dirs.dedup();
                if !view.open_tabs.contains(&request.path) {
                    view.open_tabs.push(request.path.clone());
                }
                view.selected_file = Some(request.path);
                Ok(())
            },
        )?;
        Ok(ViewShowReport::saved(session_revision, view))
    }
}
