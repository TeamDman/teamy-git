use crate::domain::BlobId;
use crate::domain::ByteRange;
use crate::domain::DiffSide;
use crate::domain::DraftId;
use crate::domain::DraftStaleness;
use crate::domain::RepoRelativePath;
use crate::store::StoredDraft;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct DraftSummary {
    pub draft_id: DraftId,
    pub path: RepoRelativePath,
    pub old_path: Option<RepoRelativePath>,
    pub side: DiffSide,
    pub blob_id: BlobId,
    pub byte_range: ByteRange,
    pub staleness: DraftStaleness,
    pub created_at: String,
    pub updated_at: String,
}

impl DraftSummary {
    pub(super) fn new(draft: &StoredDraft, staleness: DraftStaleness) -> Self {
        let anchor = &draft.anchor;
        Self {
            draft_id: draft.draft_id.clone(),
            path: anchor.path.clone(),
            old_path: anchor.old_path.clone(),
            side: anchor.side,
            blob_id: anchor.blob_id.clone(),
            byte_range: anchor.byte_range,
            staleness,
            created_at: draft.created_at.clone(),
            updated_at: draft.updated_at.clone(),
        }
    }
}
