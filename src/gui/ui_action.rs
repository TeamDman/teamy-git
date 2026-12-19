#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
    ToggleExplorer,
    ToggleRenderMode,
    NextChangedFile,
    PreviousChangedFile,
    ReloadFromStore,
}
