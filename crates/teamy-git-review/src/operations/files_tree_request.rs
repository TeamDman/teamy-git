use crate::domain::FileFilter;
use crate::domain::SessionId;
use crate::domain::ViewId;

#[derive(Clone, Debug)]
pub struct FilesTreeRequest {
    pub session_id: SessionId,
    pub view_id: ViewId,
    pub filter: FileFilter,
    pub all: bool,
    pub offset: usize,
    pub limit: usize,
}
