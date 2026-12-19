use crate::domain::DraftId;
use crate::domain::DraftStaleness;
use crate::domain::ReviewAnchor;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use core::fmt;
use facet::Facet;

#[derive(Clone, Facet, PartialEq, Eq)]
pub struct DraftDetail {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub provenance: StateProvenance,
    pub draft_id: DraftId,
    pub staleness: DraftStaleness,
    pub anchor: ReviewAnchor,
    pub body: String,
    pub created_at: String,
    pub updated_at: String,
}

impl fmt::Debug for DraftDetail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DraftDetail")
            .field("session_id", &self.session_id)
            .field("session_revision", &self.session_revision)
            .field("provenance", &self.provenance)
            .field("draft_id", &self.draft_id)
            .field("staleness", &self.staleness)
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
