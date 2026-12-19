use super::DiffSide;
use facet::Facet;

/// Last navigation target within this file. No source text is exposed.
/// Line numbers and changes are one-based.
#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
pub struct SourcePosition {
    pub head_line: Option<usize>,
    pub base_line: Option<usize>,
    #[facet(default)]
    pub side: Option<DiffSide>,
    /// One-based Unicode scalar position, including the position after the last character.
    #[facet(default)]
    pub column: Option<usize>,
    pub change: Option<usize>,
    pub change_count: usize,
    #[facet(default)]
    pub aligned_crlf_lines: usize,
    #[facet(default)]
    pub added_line_count: usize,
    #[facet(default)]
    pub deleted_line_count: usize,
}
