use crate::domain::BlobId;
use crate::domain::NonAnchorableReason;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadedBlobContent {
    Utf8Text {
        blob_id: BlobId,
        text: String,
    },
    NonAnchorable {
        blob_id: Option<BlobId>,
        reason: NonAnchorableReason,
        byte_len: usize,
    },
}
