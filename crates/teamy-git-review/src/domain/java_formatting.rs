use super::DiffSide;
use facet::Facet;

/// Changes restricted to spacing between tokens and physical line endings
/// after removing one recognized, leading SFM banner if present.
#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
pub struct JavaFormatting {
    pub banner_side: Option<DiffSide>,
    pub tokens: usize,
    pub changed_gaps: usize,
    /// Number of multiline tokens whose only difference is CRLF versus LF.
    #[facet(default)]
    pub multiline_endings: usize,
}
