use crate::domain::SessionId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionShowRequest {
    pub session_id: SessionId,
}
