use crate::domain::DiffSide;
use crate::domain::GitObjectId;
use crate::domain::LineRange;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::WordWrap;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct PreviewSnapshot {
    pub link: Option<usize>,
    /// One-based result to return to with window definition --resume.
    #[facet(default, skip_serializing_if = Option::is_none)]
    pub definition_number: Option<usize>,
    #[facet(default)]
    pub side: DiffSide,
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
