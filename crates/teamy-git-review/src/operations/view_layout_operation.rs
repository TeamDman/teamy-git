use super::OperationError;
use super::ViewLayoutRequest;
use super::ViewShowReport;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct ViewLayoutOperation;

impl ViewLayoutOperation {
    /// # Errors
    /// Rejects conflicting options, unknown views, stale revisions or failed writes.
    pub fn execute(
        store: &SessionStore,
        request: &ViewLayoutRequest,
    ) -> Result<ViewShowReport, OperationError> {
        request.update.validate().map_err(OperationError::invalid)?;
        let session = store.load_session(&request.session_id)?;
        let (view, ()) = store.mutate_view(
            &request.session_id,
            &request.view_id,
            request.expected_revision,
            |view| {
                view.split_ratios.apply(request.update);
                Ok(())
            },
        )?;
        Ok(ViewShowReport::saved(session.revision, view))
    }
}
