use crate::domain::SessionId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftListRequest {
    pub session_id: SessionId,
}
