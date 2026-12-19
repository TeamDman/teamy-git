use super::ByteRange;
use super::SyntaxKind;
use facet::Facet;

/// UTF-8 byte offsets relative to the start of the displayed line.
/// These never replace the absolute byte range required by a review anchor.
#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
pub struct SyntaxSpan {
    pub bytes: ByteRange,
    pub kind: SyntaxKind,
}
