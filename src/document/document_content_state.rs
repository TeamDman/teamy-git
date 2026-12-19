use super::DocumentBlock;
use crate::domain::BaseDeletionIndicator;
use crate::domain::ByteRange;
use crate::domain::NonAnchorableReason;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocumentContentState {
    Anchorable {
        source: String,
        added_byte_ranges: Vec<ByteRange>,
        blocks: Vec<DocumentBlock>,
        trailing_deletions: Vec<BaseDeletionIndicator>,
    },
    NonAnchorable {
        reason: NonAnchorableReason,
        byte_len: usize,
    },
}
