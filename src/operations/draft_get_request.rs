use crate::domain::DraftId;
use crate::domain::SessionId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftGetRequest {
    pub session_id: SessionId,
    pub draft_id: DraftId,
}
