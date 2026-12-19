use super::ByteRange;
use facet::Facet;

/// The opposing one-based line number and changed half-open UTF-8 byte
/// ranges in this line's text. Line terminators are compared separately.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct LineEdits {
    pub counterpart_line: usize,
    pub ranges: Vec<ByteRange>,
    pub ending_changed: bool,
}
