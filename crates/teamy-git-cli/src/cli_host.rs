use crate::cli::hub::stars::StarsTerminal;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::paths::AppHome;
use crate::window_ipc::HeadlessOptions;
use std::path::Path;

type OpenWindow =
    fn(AppHome, Option<SessionId>, Option<ViewId>, Option<HeadlessOptions>) -> eyre::Result<()>;

/// Executable-specific inputs. Headless commands need no graphics library.
#[derive(Clone, Copy, Debug)]
pub struct CliHost {
    pub version: &'static str,
    pub revision: &'static str,
    pub built_at: &'static str,
    pub source_dir: &'static Path,
    pub open_window: OpenWindow,
    pub stars_terminal: Option<StarsTerminal>,
}
