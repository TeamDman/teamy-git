use crate::domain::SessionId;
use crate::domain::ViewId;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct ReviewFoldersRequest {
    pub base: PathBuf,
    pub head: PathBuf,
    pub session_id: Option<SessionId>,
    pub view_id: Option<ViewId>,
}
