use crate::domain::SessionId;
use crate::domain::ViewId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewShowRequest {
    pub session_id: SessionId,
    pub view_id: ViewId,
}
