use crate::domain::SessionId;
use crate::domain::ViewId;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct ReviewJarsRequest {
    pub base: PathBuf,
    pub head: PathBuf,
    /// Exact child directory name when the two paths each contain a * folder.
    pub pair: Option<String>,
    pub session_id: Option<SessionId>,
    pub view_id: Option<ViewId>,
}
