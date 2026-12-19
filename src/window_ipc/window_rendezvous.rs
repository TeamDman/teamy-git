use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::domain::WindowId;
use core::fmt;
use facet::Facet;
use std::path::Path;
pub const WINDOW_IPC_PROTOCOL_VERSION: u32 = 1;
#[derive(Clone, Facet, PartialEq, Eq)]
#[facet(deny_unknown_fields)]
pub struct WindowRendezvous {
    pub protocol_version: u32,
    pub window_id: WindowId,
    pub pid: u32,
    pub session_id: SessionId,
    pub view_id: ViewId,
    pub pipe_name: String,
    pub auth_token: String,
}
impl fmt::Debug for WindowRendezvous {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowRendezvous")
            .field("protocol_version", &self.protocol_version)
            .field("window_id", &self.window_id)
            .field("pid", &self.pid)
            .field("session_id", &self.session_id)
            .field("view_id", &self.view_id)
            .field("pipe_name", &self.pipe_name)
            .field("auth_token", &"<redacted>")
            .finish()
    }
}
impl WindowRendezvous {
    pub(super) fn endpoint(dir: &Path, id: &WindowId) -> Result<String, super::WindowIpcError> {
        WindowId::parse(id.as_str()).map_err(|e| super::WindowIpcError::InvalidInput {
            detail: e.to_string(),
        })?;
        #[cfg(windows)]
        {
            let _ = dir;
            Ok(format!(r"\\.\pipe\teamy-git-win-{id}"))
        }
        #[cfg(unix)]
        dir.join(format!("{id}.sock"))
            .into_os_string()
            .into_string()
            .map_err(|_path| super::WindowIpcError::transport("non UTF-8 socket path"))
    }
}
