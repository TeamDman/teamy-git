use super::NonAnchorableReason;
use core::fmt;
use std::error::Error;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnchorResolutionError {
    EmptySelection,
    OutOfBounds {
        requested_start: usize,
        requested_end: usize,
        available_chars: usize,
    },
    AmbiguousSourceMapping {
        reason: String,
        plain_source_fallback_available: bool,
    },
    NonMonotonicSourceSpans,
    InvalidByteRange {
        detail: String,
    },
    NonAnchorableDocument {
        reason: NonAnchorableReason,
    },
}

impl fmt::Display for AnchorResolutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySelection => f.write_str("empty selection"),
            Self::OutOfBounds {
                requested_start,
                requested_end,
                available_chars,
            } => write!(
                f,
                "selection {requested_start}..{requested_end} exceeds {available_chars} characters"
            ),
            Self::AmbiguousSourceMapping { reason, .. } => {
                write!(f, "ambiguous source mapping: {reason}")
            }
            Self::NonMonotonicSourceSpans => f.write_str("source spans overlap or run backwards"),
            Self::InvalidByteRange { detail } => write!(f, "invalid byte range: {detail}"),
            Self::NonAnchorableDocument { reason } => {
                write!(f, "cannot anchor document: {reason:?}")
            }
        }
    }
}

impl Error for AnchorResolutionError {}
