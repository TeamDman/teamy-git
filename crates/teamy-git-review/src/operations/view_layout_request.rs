use crate::domain::LayoutUpdate;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewLayoutRequest {
    pub session_id: SessionId,
    pub view_id: ViewId,
    pub update: LayoutUpdate,
    pub expected_revision: Revision,
}
