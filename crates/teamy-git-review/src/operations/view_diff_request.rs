use crate::domain::DiffUpdate;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewDiffRequest {
    pub session_id: SessionId,
    pub view_id: ViewId,
    pub update: DiffUpdate,
    pub expected_revision: Revision,
}
