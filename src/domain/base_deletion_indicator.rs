use super::LineRange;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq, Copy)]
pub struct BaseDeletionIndicator {
    pub head_anchor_line: usize,
    pub base_lines: LineRange,
    pub deleted_line_count: usize,
}
