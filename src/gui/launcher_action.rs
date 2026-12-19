use crate::domain::LauncherPicker;
use crate::domain::SessionId;

#[derive(Debug)]
pub(super) enum LauncherAction {
    Refresh,
    Open,
    Resume(SessionId),
    Back,
    Pick(LauncherPicker),
    Browse(String),
    Root(String),
    AddRoot(String),
    RemoveRoot(String),
    More,
}
