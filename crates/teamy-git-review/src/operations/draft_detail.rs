use super::DraftLocation;
use crate::domain::DraftId;
use crate::domain::DraftStaleness;
use crate::domain::LineRange;
use crate::domain::ReviewAnchor;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::store::StoredDraft;
use core::fmt;
use facet::Facet;

#[derive(Clone, Facet, PartialEq, Eq)]
pub struct DraftDetail {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub provenance: StateProvenance,
    pub draft_id: DraftId,
    pub staleness: DraftStaleness,
    #[facet(default, skip_serializing_if=Option::is_none)]
    pub lines: Option<LineRange>,
    pub anchor: ReviewAnchor,
    pub body: String,
    pub created_at: String,
    pub updated_at: String,
}

impl DraftDetail {
    pub(super) fn saved(
        session_id: SessionId,
        session_revision: Revision,
        draft: &StoredDraft,
        location: DraftLocation,
    ) -> Self {
        Self {
            session_id,
            session_revision,
            provenance: StateProvenance::Saved,
            draft_id: draft.draft_id.clone(),
            staleness: location.staleness,
            lines: location.lines,
            anchor: draft.anchor.clone(),
            body: draft.body.clone(),
            created_at: draft.created_at.clone(),
            updated_at: draft.updated_at.clone(),
        }
    }
}

impl fmt::Debug for DraftDetail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DraftDetail")
            .field("session_id", &self.session_id)
            .field("session_revision", &self.session_revision)
            .field("provenance", &self.provenance)
            .field("draft_id", &self.draft_id)
            .field("staleness", &self.staleness)
            .field("lines", &self.lines)
            .field("anchor", &self.anchor)
            .field(
                "body",
                &format_args!("<redacted: {} bytes>", self.body.len()),
            )
            .field("created_at", &self.created_at)
            .field("updated_at", &self.updated_at)
            .finish()
    }
}
