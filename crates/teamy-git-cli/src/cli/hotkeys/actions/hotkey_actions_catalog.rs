use facet::Facet;
use teamy_git_review::hotkeys::ActionInfo;

/// Available hotkey actions and supported key names emitted by `teamy-git hotkeys actions`.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct HotkeyActionsCatalog {
    /// Stable hotkey actions and their effective metadata.
    pub actions: Vec<ActionInfo>,
    /// Supported key token names accepted in keybindings.
    pub supported_keys: Vec<String>,
}
