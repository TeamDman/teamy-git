use super::OperationError;
use super::ViewExplorerOperation;
use super::ViewExplorerRequest;
use super::ViewSetExplorerRequest;
use super::ViewShowReport;
use crate::domain::ExplorerAction;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct ViewSetExplorerOperation;
impl ViewSetExplorerOperation {
    /// # Errors
    /// Rejects unavailable state, revision conflicts and failed view writes.
    pub fn execute(
        store: &SessionStore,
        request: ViewSetExplorerRequest,
    ) -> Result<ViewShowReport, OperationError> {
        ViewExplorerOperation::execute(
            store,
            &ViewExplorerRequest {
                session_id: request.session_id,
                view_id: request.view_id,
                action: ExplorerAction::Visibility(request.visible),
                expected_revision: request.expected_revision,
            },
        )
    }
}
