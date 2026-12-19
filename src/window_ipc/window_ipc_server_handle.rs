use crate::domain::WindowId;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use tokio::task::JoinHandle;

#[derive(Debug)]
pub struct WindowIpcServerHandle {
    pub(super) window_id: WindowId,
    pub(super) pipe_name: String,
    pub(super) marker_path: PathBuf,
    pub(super) task: JoinHandle<()>,
}
impl WindowIpcServerHandle {
    #[must_use]
    pub fn window_id(&self) -> &WindowId {
        &self.window_id
    }
    #[must_use]
    pub fn pipe_name(&self) -> &str {
        &self.pipe_name
    }
    #[must_use]
    pub fn marker_path(&self) -> &Path {
        &self.marker_path
    }
    pub fn shutdown(self) {
        drop(self);
    }
}
impl Drop for WindowIpcServerHandle {
    fn drop(&mut self) {
        self.task.abort();
        let _ = fs::remove_file(&self.marker_path);
        #[cfg(unix)]
        let _ = fs::remove_file(&self.pipe_name);
    }
}
