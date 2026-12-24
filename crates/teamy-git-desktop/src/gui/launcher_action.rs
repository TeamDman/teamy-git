use crate::domain::LauncherPicker;
use crate::domain::SessionId;
use crate::window_ipc::ChoiceRequest;
use crate::window_ipc::RevisionPickerRequest;

#[derive(Debug)]
pub(super) enum LauncherAction {
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "Constructed by legacy standalone launcher tests; shell handles commands directly"
        )
    )]
    Commands,
    Compare,
    Refresh,
    Open,
    Resume(SessionId),
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "Constructed by legacy standalone launcher tests; shell uses tabs instead"
        )
    )]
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
