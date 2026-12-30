/// Live or bound keyboard modifier flags (`Ctrl`, `Alt`, `Shift`, `Super`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "Represents the four independent keyboard modifier flags (Ctrl, Alt, Shift, Super)"
)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct KeyModifiersState {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_key: bool,
}

impl KeyModifiersState {
    pub const NONE: Self = Self {
        ctrl: false,
        alt: false,
        shift: false,
        super_key: false,
    };

    #[must_use]
    pub const fn is_empty(self) -> bool {
        !self.ctrl && !self.alt && !self.shift && !self.super_key
    }

    /// Format held modifiers as a live preview pill such as `Ctrl+Shift+…`.
    #[must_use]
    pub fn preview_label(self) -> Option<String> {
        if self.is_empty() {
            return None;
        }
        let mut out = String::new();
        for (active, label) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
            (self.super_key, "Super+"),
        ] {
            if active {
                out.push_str(label);
            }
        }
        out.push('…');
        Some(out)
    }
}
