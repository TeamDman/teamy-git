use crate::domain::GitObjectId;
use crate::domain::LineRange;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::WordWrap;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct PreviewSnapshot {
    pub link: Option<usize>,
    pub commit: GitObjectId,
    pub path: RepoRelativePath,
    pub mode: RenderMode,
    #[facet(default = 50)]
    pub source_percent: u8,
    #[facet(default)]
    pub wrap: WordWrap,
    /// Source range currently highlighted in this reference.
    pub focus: Option<LineRange>,
    /// Original destination of the link or direct file request.
    #[facet(default)]
    pub citation: Option<LineRange>,
    pub line_count: usize,
}
