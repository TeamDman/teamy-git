use super::FilesListOperation;
use super::OperationError;
use super::ViewSelectFileRequest;
use super::ViewShowReport;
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
        let (view, ()) = store.mutate_view(
            &request.session_id,
            &request.view_id,
            request.expected_revision,
            |view| {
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
        Ok(ViewShowReport::saved(session.revision, view))
    }
}
