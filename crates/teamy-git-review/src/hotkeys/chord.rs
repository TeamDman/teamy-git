use eyre::bail;
use std::fmt;
use std::str::FromStr;

/// Portable logical keys. The desktop maps these to egui keys, the CLI has no GUI dependency.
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

/// A single simultaneous key combination. Escape is reserved for cancelling capture.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    key: &'static str,
}

impl Chord {
    #[must_use]
    pub fn new(key: &str, ctrl: bool, alt: bool, shift: bool) -> Option<Self> {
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
        Some(Self {
            ctrl,
            alt,
            shift,
            key,
        })
    }

    #[must_use]
    pub fn reserved_for_clipboard(self) -> bool {
        // The Windows backend translates these to Cut/Copy/Paste before we can
        // identify the key. The existing export chord is paired on X release.
        self.ctrl
            && (matches!(self.key, "C" | "V" | "Insert")
                || (self.key == "X" && (!self.shift || self.alt)))
            || self.shift && matches!(self.key, "Delete" | "Insert")
    }

    #[must_use]
    pub const fn key(self) -> &'static str {
        self.key
    }
}

impl FromStr for Chord {
    type Err = eyre::Report;
    fn from_str(s: &str) -> eyre::Result<Self> {
        let mut parts = s.split('+').map(str::trim);
        let key = parts.next_back().unwrap_or_default();
        let Some(mut chord) = Self::new(key, false, false, false) else {
            bail!("Unsupported key in '{s}'. Use one key with optional Ctrl, Alt and Shift");
        };
        for modifier in parts {
            match modifier.to_ascii_lowercase().as_str() {
                "ctrl" | "control" if !chord.ctrl => chord.ctrl = true,
                "alt" if !chord.alt => chord.alt = true,
                "shift" if !chord.shift => chord.shift = true,
                _ => {
                    bail!("Unknown or duplicate modifier '{modifier}' in '{s}'");
                }
            }
        }
        Ok(chord)
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (active, label) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ] {
            if active {
                f.write_str(label)?;
            }
        }
        f.write_str(self.key)
    }
}
