use super::ReviewPairsOperation;
use crate::domain::SessionId;
use crate::domain::ViewId;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct ReviewFoldersRequest {
    pub base: PathBuf,
    pub head: PathBuf,
    pub session_id: Option<SessionId>,
    pub view_id: Option<ViewId>,
}

impl ReviewFoldersRequest {
    /// A key from the launcher may refer to a folder that was removed or
    /// replaced after the picker closed. Check both roots again on submit.
    /// # Errors
    /// Returns discovery errors and rejects unlisted pair keys.
    pub fn select_pair(mut self, key: Option<&str>) -> eyre::Result<Self> {
        if let Some(key) = key {
            let selected = ReviewPairsOperation::execute(&self.base, &self.head)?.resolve(key)?;
            self.base = selected.base.into();
            self.head = selected.head.into();
        }
        Ok(self)
    }
}
