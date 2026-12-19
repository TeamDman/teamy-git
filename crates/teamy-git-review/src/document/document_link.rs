use super::LinkTarget;
use crate::domain::ByteRange;
use facet::Facet;

/// The complete Markdown token, including syntax, and its visible label.
/// Source bytes and displayed Unicode character indices are zero-based, half open.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct DocumentLink {
    pub number: usize,
    pub line: usize,
    pub source_bytes: ByteRange,
    pub block: usize,
    pub start_char: usize,
    pub end_char: usize,
    pub label: String,
    pub destination: String,
    pub target: LinkTarget,
}
