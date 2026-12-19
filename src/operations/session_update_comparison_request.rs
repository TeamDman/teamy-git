use crate::domain::GitObjectId;
use crate::domain::Revision;
use crate::domain::SessionId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionUpdateComparisonRequest {
    pub session_id: SessionId,
    pub base: GitObjectId,
    pub merge_base: Option<GitObjectId>,
    pub head: GitObjectId,
    pub expected_revision: Revision,
}
