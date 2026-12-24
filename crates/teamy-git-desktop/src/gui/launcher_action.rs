use crate::domain::LauncherPicker;
use crate::domain::SessionId;
use crate::window_ipc::ChoiceRequest;
use crate::window_ipc::RevisionPickerRequest;

#[derive(Debug)]
pub(super) enum LauncherAction {
    Commands,
    Compare,
    Refresh,
    Open,
    Resume(SessionId),
    Back,
    Pick(LauncherPicker),
    #[cfg(windows)]
    Browse(LauncherPicker),
    Revisions(RevisionPickerRequest),
    Choices(ChoiceRequest),
    Root(String),
    RemoveRoot(String),
    Archive(SessionId, bool),
}
