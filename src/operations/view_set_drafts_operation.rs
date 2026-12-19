use super::OperationError;
use super::ViewSetDraftsRequest;
use super::ViewShowReport;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct ViewSetDraftsOperation;
impl ViewSetDraftsOperation {
    /// # Errors
    /// Rejects unavailable state, revision conflicts and failed view writes.
    pub fn execute(
        store: &SessionStore,
        request: ViewSetDraftsRequest,
    ) -> Result<ViewShowReport, OperationError> {
        let (session_id, view_id) = (request.session_id, request.view_id);
        let session = store.load_session(&session_id)?;

        let (view, ()) =
            store.mutate_view(&session_id, &view_id, request.expected_revision, |view| {
                view.drafts_visible = request.visible;
                Ok(())
            })?;
        Ok(ViewShowReport::saved(session.revision, view))
    }
}
