use crate::domain::DraftId;
use crate::domain::ReviewAnchor;
use core::fmt;
use facet::Facet;

#[derive(Clone, Facet, PartialEq, Eq)]
#[facet(deny_unknown_fields)]
pub struct StoredDraft {
    pub draft_id: DraftId,
    pub anchor: ReviewAnchor,
    pub body: String,
    pub created_at: String,
    pub updated_at: String,
}

impl fmt::Debug for StoredDraft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoredDraft")
            .field("draft_id", &self.draft_id)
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
