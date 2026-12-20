use crate::domain::DiffSide;
use crate::domain::LineRange;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilesPreviewRequest {
    pub session_id: SessionId,
    pub side: DiffSide,
    pub path: RepoRelativePath,
    pub link: Option<usize>,
    pub repo: Option<PathBuf>,
    pub lines: Option<LineRange>,
    pub context: Option<usize>,
    pub syntax: bool,
    pub if_revision: Option<Revision>,
}
