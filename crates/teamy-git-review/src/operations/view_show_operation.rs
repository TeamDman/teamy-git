use super::OperationError;
use super::ViewShowReport;
use super::ViewShowRequest;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct ViewShowOperation;
impl ViewShowOperation {
    /// # Errors
    /// Propagates session and view read failures.
    pub fn execute(
        store: &SessionStore,
        request: ViewShowRequest,
    ) -> Result<ViewShowReport, OperationError> {
        let (session_id, view_id) = (request.session_id, request.view_id);
        let session = store.load_session(&session_id)?;
        let view = store.load_view(&session_id, &view_id)?;
        Ok(ViewShowReport::saved(session.revision, view))
    }
}
