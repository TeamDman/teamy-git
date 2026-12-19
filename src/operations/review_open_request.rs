use crate::domain::GitObjectId;
use crate::domain::SessionId;
use crate::domain::ViewId;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewOpenRequest {
    pub repo_path: PathBuf,
    pub base: GitObjectId,
    pub merge_base: Option<GitObjectId>,
    pub head: GitObjectId,
    pub remote_url: Option<String>,
    pub pr_number: Option<u64>,
    pub session_id: Option<SessionId>,
    pub view_id: Option<ViewId>,
}
