use eframe::egui::Key;
use eframe::egui::Modifiers;
use teamy_git_review::hotkeys::KeyModifiersState;
use teamy_git_review::hotkeys::KeyStroke;

/// Translate egui modifiers into app-agnostic [`KeyModifiersState`].
#[must_use]
pub(super) const fn egui_modifiers_state(modifiers: Modifiers) -> KeyModifiersState {
    KeyModifiersState {
        ctrl: modifiers.ctrl || (modifiers.command && !modifiers.mac_cmd),
        alt: modifiers.alt,
        shift: modifiers.shift,
        super_key: modifiers.mac_cmd,
    }
}

/// Translate one egui logical key press and its modifiers into a [`KeyStroke`].
#[must_use]
pub(super) fn egui_key_to_stroke(key: Key, modifiers: Modifiers) -> Option<KeyStroke> {
    KeyStroke::with_modifiers(key.name(), egui_modifiers_state(modifiers))
}
