#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
    ToggleExplorer,
    FindFile,
    ToggleDrafts,
    ToggleRenderMode,
    NextChangedFile,
    PreviousChangedFile,
    ReloadFromStore,
}
