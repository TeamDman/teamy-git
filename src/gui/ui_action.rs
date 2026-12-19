#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
    CloseTab,
    CloseAllTabs,
    NextTab,
    PreviousTab,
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
