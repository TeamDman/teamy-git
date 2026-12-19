use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewSelectFileRequest {
    pub session_id: SessionId,
    pub view_id: ViewId,
    pub path: RepoRelativePath,
    pub expected_revision: Revision,
}
