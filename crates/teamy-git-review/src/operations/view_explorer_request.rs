use crate::domain::ExplorerAction;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewExplorerRequest {
    pub session_id: SessionId,
    pub view_id: ViewId,
    pub expected_revision: Revision,
    pub action: ExplorerAction,
}
