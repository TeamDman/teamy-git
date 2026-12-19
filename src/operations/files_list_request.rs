use crate::domain::SessionId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilesListRequest {
    pub session_id: SessionId,
}
