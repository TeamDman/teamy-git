use super::ByteRange;
use super::LineEdits;
use super::LineEnding;
use super::SyntaxSpan;
use core::fmt;
use facet::Facet;

/// One line on one or both sides of the comparison. Only nonempty head text
/// has an anchorable byte range. Line numbers are one-based.
#[derive(Clone, Facet, PartialEq, Eq)]
pub struct DiffLine {
    pub base_line: Option<usize>,
    pub head_line: Option<usize>,
    pub head_bytes: Option<ByteRange>,
    pub text: String,
    pub ending: LineEnding,
    #[facet(default, skip_serializing_if = Vec::is_empty)]
    pub syntax: Vec<SyntaxSpan>,
    #[facet(default, skip_serializing_if=Option::is_none)]
    pub inline: Option<Box<LineEdits>>,
}

impl DiffLine {
    #[must_use]
    pub const fn is_change(&self) -> bool {
        self.base_line.is_none() || self.head_line.is_none()
    }
}

impl fmt::Debug for DiffLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DiffLine")
            .field("base_line", &self.base_line)
            .field("head_line", &self.head_line)
            .field("head_bytes", &self.head_bytes)
            .field("ending", &self.ending)
            .finish_non_exhaustive()
    }
}
