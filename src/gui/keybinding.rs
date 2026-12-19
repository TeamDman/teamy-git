use super::FocusScope;
use super::UiAction;
use eframe::egui::Key;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keybinding {
    pub action: UiAction,
    pub scope: FocusScope,
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub label: &'static str,
}

impl Keybinding {
    pub(super) const fn new(
        action: UiAction,
        scope: FocusScope,
        key: Key,
        ctrl: bool,
        shift: bool,
        label: &'static str,
    ) -> Self {
        Self {
            action,
            scope,
            key,
            ctrl,
            shift,
            label,
        }
    }
}
