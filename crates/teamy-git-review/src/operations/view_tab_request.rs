use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::TabAction;
use crate::domain::ViewId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewTabRequest {
    pub session_id: SessionId,
    pub view_id: ViewId,
    pub action: TabAction,
    pub expected_revision: Revision,
}
