use crate::domain::GitObjectId;
use crate::domain::LineRange;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct PreviewSnapshot {
    pub link: Option<usize>,
    pub commit: GitObjectId,
    pub path: RepoRelativePath,
    pub mode: RenderMode,
    pub focus: Option<LineRange>,
    pub line_count: usize,
}
