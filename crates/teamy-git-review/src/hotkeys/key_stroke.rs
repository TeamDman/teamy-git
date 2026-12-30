use super::KeyModifiersState;
use eyre::bail;
use std::fmt;
use std::str::FromStr;

/// Portable logical keys. Desktop frontends map these to egui keys while the CLI
/// and shared registry remain GUI-independent.
pub const KEY_NAMES: &[&str] = &[
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "F13",
    "F14",
    "F15",
    "F16",
    "F17",
    "F18",
    "F19",
    "F20",
    "F21",
    "F22",
    "F23",
    "F24",
    "Left",
    "Right",
    "Up",
    "Down",
    "PageUp",
    "PageDown",
    "Home",
    "End",
    "Enter",
    "Tab",
    "Space",
    "Insert",
    "Delete",
    "Backspace",
    "`",
    "Minus",
    "Equals",
    "Plus",
    "Comma",
    "Period",
    "Slash",
    "Backslash",
    "Semicolon",
    "Quote",
    "OpenBracket",
    "CloseBracket",
];

/// A single simultaneous key combination (for example `Ctrl+K` or `Shift+B`).
///
/// Escape is reserved for cancelling recording and pending chords.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct KeyStroke {
    pub modifiers: KeyModifiersState,
    key: &'static str,
}

impl KeyStroke {
    #[must_use]
    pub fn new(key: &str, ctrl: bool, alt: bool, shift: bool) -> Option<Self> {
        Self::with_modifiers(
            key,
            KeyModifiersState {
                ctrl,
                alt,
                shift,
                super_key: false,
            },
        )
    }

    #[must_use]
    pub fn with_modifiers(key: &str, modifiers: KeyModifiersState) -> Option<Self> {
        let key = match key.to_ascii_lowercase().as_str() {
            "backtick" | "backquote" => "`",
            "arrowleft" => "Left",
            "arrowright" => "Right",
            "arrowup" => "Up",
            "arrowdown" => "Down",
            "-" => "Minus",
            "=" => "Equals",
            _ => key,
        };
        let key = KEY_NAMES
            .iter()
            .copied()
            .find(|name| name.eq_ignore_ascii_case(key))?;
        Some(Self { modifiers, key })
    }

    #[must_use]
    pub const fn key(self) -> &'static str {
        self.key
    }

    #[must_use]
    pub const fn modifiers(self) -> KeyModifiersState {
        self.modifiers
    }

    #[must_use]
    pub fn reserved_for_clipboard(self) -> bool {
        // The Windows backend translates these to Cut/Copy/Paste before we can
        // identify the key. The existing export chord is paired on X release.
        self.modifiers.ctrl
            && (matches!(self.key, "C" | "V" | "Insert")
                || (self.key == "X" && (!self.modifiers.shift || self.modifiers.alt)))
            || self.modifiers.shift && matches!(self.key, "Delete" | "Insert")
    }
}

impl FromStr for KeyStroke {
    type Err = eyre::Report;

    fn from_str(s: &str) -> eyre::Result<Self> {
        let mut parts = s.split('+').map(str::trim);
        let key = parts.next_back().unwrap_or_default();
        let Some(mut stroke) = Self::with_modifiers(key, KeyModifiersState::NONE) else {
            bail!("Unsupported key in '{s}'. Use one key with optional Ctrl, Alt, Shift and Super");
        };
        for modifier in parts {
            match modifier.to_ascii_lowercase().as_str() {
                "ctrl" | "control" if !stroke.modifiers.ctrl => stroke.modifiers.ctrl = true,
                "alt" if !stroke.modifiers.alt => stroke.modifiers.alt = true,
                "shift" if !stroke.modifiers.shift => stroke.modifiers.shift = true,
                "super" | "meta" | "cmd" | "win" if !stroke.modifiers.super_key => {
                    stroke.modifiers.super_key = true;
                }
                _ => {
                    bail!("Unknown or duplicate modifier '{modifier}' in '{s}'");
                }
            }
        }
        Ok(stroke)
    }
}

impl fmt::Display for KeyStroke {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (active, label) in [
            (self.modifiers.ctrl, "Ctrl+"),
            (self.modifiers.alt, "Alt+"),
            (self.modifiers.shift, "Shift+"),
            (self.modifiers.super_key, "Super+"),
        ] {
            if active {
                f.write_str(label)?;
            }
        }
        f.write_str(self.key)
    }
}
