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
