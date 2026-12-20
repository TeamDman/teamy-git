use super::UiAction;
use crate::domain::ClassView;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker;

/// A palette selection uses the same typed actions as the visible controls.
/// Command text is only a hint for the CLI and is never executed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PaletteAction {
    Dismiss,
    Mode(LauncherMode),
    Pick(LauncherPicker),
    Refresh,
    Submit,
    Reviews,
    Compare,
    Reader(UiAction),
    Class(ClassView),
    Comment,
}
