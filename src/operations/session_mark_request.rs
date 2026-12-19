use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::Revision;
use crate::domain::SessionId;

#[derive(Clone, Debug)]
pub struct SessionMarkRequest {
    pub session_id: SessionId,
    pub paths: Vec<RepoRelativePath>,
    pub status: ReviewStatus,
    pub expected_revision: Revision,
}
