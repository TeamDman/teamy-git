use crate::domain::BlobId;
use crate::domain::ByteRange;
use crate::domain::DiffSide;
use crate::domain::DraftId;
use crate::domain::RepoRelativePath;
use facet::Facet;

/// Identifies an edit without revealing comment text or its source quote.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct LiveEditorSnapshot {
    pub revision: u64,
    pub draft_id: Option<DraftId>,
    pub path: RepoRelativePath,
    #[facet(default)]
    pub side: DiffSide,
    pub blob_id: BlobId,
    pub byte_range: ByteRange,
    pub conflict: bool,
    #[facet(default)]
    pub confirming_close: bool,
}
