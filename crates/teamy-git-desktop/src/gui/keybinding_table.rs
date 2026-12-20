use super::FocusScope;
use super::Keybinding;
use super::UiAction;
use eframe::egui::Key;
use eframe::egui::Modifiers;
#[derive(Debug)]
pub struct KeybindingTable;
impl KeybindingTable {
    #[must_use]
    pub const fn default_bindings() -> &'static [Keybinding] {
        Self::BINDINGS
    }
    const BINDINGS: &'static [Keybinding] = {
        use FocusScope::Global;
        use FocusScope::NonTextInput;
        use UiAction as Action;
        &[
            Keybinding::alt(Action::Back, Key::ArrowLeft, "Alt+Left"),
            Keybinding::alt(Action::Forward, Key::ArrowRight, "Alt+Right"),
            Keybinding::alt(Action::ToggleWrap, Key::Z, "Alt+Z"),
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
            Keybinding::new(Action::SaveDraft, Global, Key::S, true, false, "Ctrl+S"),
            Keybinding::new(
                Action::ToggleSplit,
                Global,
                Key::S,
                true,
                true,
                "Ctrl+Shift+S",
            ),
            Keybinding::new(
                Action::ToggleContext,
                Global,
                Key::H,
                true,
                true,
                "Ctrl+Shift+H",
            ),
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
            Keybinding::new(Action::ReviewChecks, Global, Key::F8, false, false, "F8"),
            Keybinding::new(
                Action::ExportDrafts,
                Global,
                Key::X,
                true,
                true,
                "Ctrl+Shift+X",
            ),
            Keybinding::new(Action::ShowLinks, Global, Key::K, true, false, "Ctrl+K"),
            Keybinding::new(Action::FindSymbol, Global, Key::T, true, false, "Ctrl+T"),
            Keybinding::new(
                Action::GoToDefinition,
                Global,
                Key::F12,
                false,
                false,
                "F12",
            ),
            Keybinding::new(
                Action::FileOutline,
                Global,
                Key::O,
                true,
                true,
                "Ctrl+Shift+O",
            ),
            Keybinding::new(
                Action::SearchFiles,
                Global,
                Key::F,
                true,
                true,
                "Ctrl+Shift+F",
            ),
            Keybinding::new(Action::FindText, Global, Key::F, true, false, "Ctrl+F"),
            Keybinding::new(Action::NextMatch, Global, Key::F3, false, false, "F3"),
            Keybinding::new(
                Action::PreviousMatch,
                Global,
                Key::F3,
                false,
                true,
                "Shift+F3",
            ),
            Keybinding::new(Action::BrowseHead, Global, Key::U, true, false, "Ctrl+U"),
            Keybinding::new(Action::FocusExplorer, Global, Key::E, true, false, "Ctrl+E"),
            Keybinding::new(Action::FindFile, Global, Key::P, true, false, "Ctrl+P"),
            Keybinding::new(
                Action::ToggleTree,
                Global,
                Key::L,
                true,
                true,
                "Ctrl+Shift+L",
            ),
            Keybinding::new(
                Action::RevealFile,
                Global,
                Key::R,
                true,
                true,
                "Ctrl+Shift+R",
            ),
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
                Action::ToggleMarkdownSplit,
                Global,
                Key::B,
                true,
                true,
                "Ctrl+Shift+B",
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
        ]
    };
    #[must_use]
    pub fn resolve(key: Key, modifiers: Modifiers, text_input_focused: bool) -> Option<UiAction> {
        Self::default_bindings()
            .iter()
            .find(|b| {
                b.key == key
                    && b.ctrl == modifiers.ctrl
                    && b.shift == modifiers.shift
                    && b.alt == modifiers.alt
                    && !modifiers.mac_cmd
                    && (!text_input_focused || b.scope == FocusScope::Global)
            })
            .map(|b| b.action)
    }
}
#[test]
fn focus_scopes() {
    for focused in [true, false] {
        for (key, modifiers, action) in [
            (Key::ArrowLeft, Modifiers::ALT, UiAction::Back),
            (Key::ArrowRight, Modifiers::ALT, UiAction::Forward),
            (Key::Z, Modifiers::ALT, UiAction::ToggleWrap),
            (Key::E, Modifiers::CTRL, UiAction::FocusExplorer),
            (Key::F, Modifiers::CTRL, UiAction::FindText),
            (
                Key::F,
                Modifiers::CTRL | Modifiers::SHIFT,
                UiAction::SearchFiles,
            ),
            (Key::F3, Modifiers::NONE, UiAction::NextMatch),
            (Key::F3, Modifiers::SHIFT, UiAction::PreviousMatch),
            (Key::F8, Modifiers::NONE, UiAction::ReviewChecks),
            (Key::F12, Modifiers::NONE, UiAction::GoToDefinition),
            (
                Key::O,
                Modifiers::CTRL | Modifiers::SHIFT,
                UiAction::FileOutline,
            ),
            (Key::U, Modifiers::CTRL, UiAction::BrowseHead),
            (
                Key::B,
                Modifiers::CTRL | Modifiers::SHIFT,
                UiAction::ToggleMarkdownSplit,
            ),
            (
                Key::X,
                Modifiers::CTRL | Modifiers::SHIFT,
                UiAction::ExportDrafts,
            ),
            (Key::K, Modifiers::CTRL, UiAction::ShowLinks),
            (Key::T, Modifiers::CTRL, UiAction::FindSymbol),
            (Key::S, Modifiers::CTRL, UiAction::SaveDraft),
            (
                Key::S,
                Modifiers::CTRL | Modifiers::SHIFT,
                UiAction::ToggleSplit,
            ),
            (
                Key::H,
                Modifiers::CTRL | Modifiers::SHIFT,
                UiAction::ToggleContext,
            ),
        ] {
            assert_eq!(
                KeybindingTable::resolve(key, modifiers, focused),
                Some(action)
            );
        }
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
