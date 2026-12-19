use crate::domain::DraftId;
use crate::domain::Revision;
use crate::domain::SessionId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftDeleteRequest {
    pub session_id: SessionId,
    pub draft_id: DraftId,
    pub expected_revision: Revision,
}
