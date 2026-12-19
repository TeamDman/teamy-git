use crate::domain::DraftId;
use crate::domain::Revision;
use crate::domain::SessionId;
use core::fmt;
use facet::Facet;

#[derive(Clone, Facet, PartialEq, Eq)]
pub struct DraftUpdateRequest {
    pub session_id: SessionId,
    pub draft_id: DraftId,
    pub body: String,
    pub expected_revision: Revision,
}

impl fmt::Debug for DraftUpdateRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DraftUpdateRequest")
            .field("session_id", &self.session_id)
            .field("draft_id", &self.draft_id)
            .field(
                "body",
                &format_args!("<redacted: {} bytes>", self.body.len()),
            )
            .field("expected_revision", &self.expected_revision)
            .finish()
    }
}
