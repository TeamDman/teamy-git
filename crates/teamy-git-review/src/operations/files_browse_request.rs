use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;

#[derive(Debug)]
pub struct FilesBrowseRequest {
    pub session_id: SessionId,
    pub side: DiffSide,
    pub directory: Option<RepoRelativePath>,
    pub query: String,
    pub recursive: bool,
    pub offset: usize,
    pub limit: usize,
}
