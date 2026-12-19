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
        &[
            Keybinding {
                action: UiAction::GoToLine,
                scope: FocusScope::Global,
                key: Key::G,
                ctrl: true,
                shift: false,
                label: "Ctrl+G",
            },
            Keybinding {
                action: UiAction::NextChange,
                scope: FocusScope::Global,
                key: Key::F7,
                ctrl: false,
                shift: false,
                label: "F7",
            },
            Keybinding {
                action: UiAction::PreviousChange,
                scope: FocusScope::Global,
                key: Key::F7,
                ctrl: false,
                shift: true,
                label: "Shift+F7",
            },
            Keybinding {
                action: UiAction::FindFile,
                scope: FocusScope::Global,
                key: Key::P,
                ctrl: true,
                shift: false,
                label: "Ctrl+P",
            },
            Keybinding {
                action: UiAction::ToggleExplorer,
                scope: FocusScope::Global,
                key: Key::E,
                ctrl: true,
                shift: true,
                label: "Ctrl+Shift+E",
            },
            Keybinding {
                action: UiAction::ToggleDrafts,
                scope: FocusScope::Global,
                key: Key::D,
                ctrl: true,
                shift: true,
                label: "Ctrl+Shift+D",
            },
            Keybinding {
                action: UiAction::ToggleRenderMode,
                scope: FocusScope::Global,
                key: Key::M,
                ctrl: true,
                shift: true,
                label: "Ctrl+Shift+M",
            },
            Keybinding {
                action: UiAction::NextChangedFile,
                scope: FocusScope::NonTextInput,
                key: Key::Backtick,
                ctrl: false,
                shift: false,
                label: "`",
            },
            Keybinding {
                action: UiAction::PreviousChangedFile,
                scope: FocusScope::NonTextInput,
                key: Key::Backtick,
                ctrl: false,
                shift: true,
                label: "Shift+`",
            },
            Keybinding {
                action: UiAction::ReloadFromStore,
                scope: FocusScope::NonTextInput,
                key: Key::R,
                ctrl: true,
                shift: false,
                label: "Ctrl+R",
            },
        ]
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
