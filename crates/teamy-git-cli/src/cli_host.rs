use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::paths::AppHome;
use std::path::Path;

/// Executable-specific inputs. Headless commands need no graphics library.
#[derive(Clone, Copy, Debug)]
pub struct CliHost {
    pub version: &'static str,
    pub revision: &'static str,
    pub built_at: &'static str,
    pub source_dir: &'static Path,
    pub open_window: fn(AppHome, Option<SessionId>, Option<ViewId>) -> eyre::Result<()>,
}
