use super::ByteRange;
use super::LineEdits;
use super::LineEnding;
use super::SyntaxSpan;
use core::fmt;
use core::ops::Range;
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
    /// Convert a half-open Unicode character selection on the head side to
    /// pinned UTF-8 bytes. Line endings and deleted text cannot be selected.
    #[must_use]
    pub fn head_selection(&self, chars: Range<usize>) -> Option<ByteRange> {
        let bytes = self.head_bytes?;
        if self.head_line.is_none() || chars.is_empty() || bytes.len() != self.text.len() {
            return None;
        }
        let mut offsets = self
            .text
            .char_indices()
            .map(|(i, _)| i)
            .chain([self.text.len()]);
        let start = offsets.nth(chars.start)?;
        let end = offsets.nth(chars.end - chars.start - 1)?;
        ByteRange::new(bytes.start + start, bytes.start + end).ok()
    }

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

#[test]
fn source_selection_preserves_utf8_and_excludes_terminators() {
    use crate::document::SourceDiff;
    let diff = SourceDiff::head_only("first\r\né🌱z\r\n\r\n");
    let mut line = diff.lines[1].clone();
    assert_eq!(
        line.head_selection(1..2),
        Some(ByteRange { start: 9, end: 13 })
    );
    assert_eq!(
        line.head_selection(0..3),
        Some(ByteRange { start: 7, end: 14 })
    );
    assert_eq!(line.head_selection(0..0), None);
    assert_eq!(line.head_selection(0..4), None);
    assert_eq!(line.head_selection(4..5), None);
    assert_eq!(diff.lines[2].head_selection(0..1), None);
    line.head_line = None;
    assert_eq!(line.head_selection(0..1), None);
}
