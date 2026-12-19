use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewSetExplorerRequest {
    pub session_id: SessionId,
    pub view_id: ViewId,
    pub visible: bool,
    pub expected_revision: Revision,
}
