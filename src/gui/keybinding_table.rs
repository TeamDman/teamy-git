use super::FocusScope;
use super::Keybinding;
use super::UiAction;
use eframe::egui::Key;
use eframe::egui::Modifiers;
#[derive(Debug)]
pub struct KeybindingTable;
impl KeybindingTable {
    #[must_use]
    pub fn default_bindings() -> &'static [Keybinding] {
        use FocusScope::Global;
        use FocusScope::NonTextInput;
        use UiAction as Action;
        const BINDINGS: &[Keybinding] = &[
            Keybinding::new(Action::CloseTab, Global, Key::W, true, false, "Ctrl+W"),
            Keybinding::new(
                Action::CloseAllTabs,
                Global,
                Key::W,
                true,
                true,
                "Ctrl+Shift+W",
            ),
            Keybinding::new(
                Action::PreviousTab,
                Global,
                Key::Tab,
                true,
                true,
                "Ctrl+Shift+Tab",
            ),
            Keybinding::new(Action::NextTab, Global, Key::Tab, true, false, "Ctrl+Tab"),
            Keybinding::new(Action::GoToLine, Global, Key::G, true, false, "Ctrl+G"),
            Keybinding::new(Action::NextChange, Global, Key::F7, false, false, "F7"),
            Keybinding::new(
                Action::PreviousChange,
                Global,
                Key::F7,
                false,
                true,
                "Shift+F7",
            ),
            Keybinding::new(
                Action::ToggleReviewed,
                NonTextInput,
                Key::V,
                false,
                false,
                "V",
            ),
            Keybinding::new(Action::FindFile, Global, Key::P, true, false, "Ctrl+P"),
            Keybinding::new(
                Action::ToggleExplorer,
                Global,
                Key::E,
                true,
                true,
                "Ctrl+Shift+E",
            ),
            Keybinding::new(
                Action::ToggleDrafts,
                Global,
                Key::D,
                true,
                true,
                "Ctrl+Shift+D",
            ),
            Keybinding::new(
                Action::ToggleRenderMode,
                Global,
                Key::M,
                true,
                true,
                "Ctrl+Shift+M",
            ),
            Keybinding::new(
                Action::NextChangedFile,
                NonTextInput,
                Key::Backtick,
                false,
                false,
                "`",
            ),
            Keybinding::new(
                Action::PreviousChangedFile,
                NonTextInput,
                Key::Backtick,
                false,
                true,
                "Shift+`",
            ),
            Keybinding::new(
                Action::ReloadFromStore,
                NonTextInput,
                Key::R,
                true,
                false,
                "Ctrl+R",
            ),
        ];
        BINDINGS
    }
    #[must_use]
    pub fn resolve(key: Key, modifiers: Modifiers, text_input_focused: bool) -> Option<UiAction> {
        Self::default_bindings()
            .iter()
            .find(|b| {
                b.key == key
                    && b.ctrl == modifiers.ctrl
                    && b.shift == modifiers.shift
                    && !modifiers.alt
                    && !modifiers.mac_cmd
                    && (!text_input_focused || b.scope == FocusScope::Global)
            })
            .map(|b| b.action)
    }
}
#[test]
fn focus_scopes() {
    for focused in [true, false] {
        assert_eq!(
            KeybindingTable::resolve(Key::V, Modifiers::NONE, focused),
            (!focused).then_some(UiAction::ToggleReviewed)
        );
        assert_eq!(
            KeybindingTable::resolve(Key::E, Modifiers::CTRL | Modifiers::SHIFT, focused),
            Some(UiAction::ToggleExplorer)
        );
        assert_eq!(
            KeybindingTable::resolve(Key::Backtick, Modifiers::NONE, focused),
            (!focused).then_some(UiAction::NextChangedFile)
        );
        assert_eq!(
            KeybindingTable::resolve(Key::Backtick, Modifiers::SHIFT, focused),
            (!focused).then_some(UiAction::PreviousChangedFile)
        );
    }
}
