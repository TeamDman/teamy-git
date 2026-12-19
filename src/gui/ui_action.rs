#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
    ToggleExplorer,
    ToggleDrafts,
    ToggleRenderMode,
    NextChangedFile,
    PreviousChangedFile,
    ReloadFromStore,
}
