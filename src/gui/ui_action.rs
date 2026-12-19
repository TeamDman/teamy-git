#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
    ToggleExplorer,
    FindFile,
    ToggleDrafts,
    ToggleRenderMode,
    NextChange,
    PreviousChange,
    GoToLine,
    NextChangedFile,
    PreviousChangedFile,
    ReloadFromStore,
}
