use super::KeySequenceConflictKind;
use super::KeyStroke;
use eyre::eyre;
use std::fmt;
use std::iter;
use std::mem;
use std::str::FromStr;

/// Maximum number of sequential strokes in a VS Code-style chord.
pub const MAX_KEY_SEQUENCE_STROKES: usize = 2;

/// A validated single-stroke shortcut (`Shift+B`) or two-stroke chord (`Ctrl+K Ctrl+S`).
///
/// Serialized canonically as space-separated [`KeyStroke`] tokens, preserving
/// full backward compatibility with single-stroke `keybindings.json` entries.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct KeySequence {
    first: KeyStroke,
    second: Option<KeyStroke>,
}

impl KeySequence {
    #[must_use]
    pub const fn single(stroke: KeyStroke) -> Self {
        Self {
            first: stroke,
            second: None,
        }
    }

    #[must_use]
    pub const fn chord(first: KeyStroke, second: KeyStroke) -> Self {
        Self {
            first,
            second: Some(second),
        }
    }

    /// Build a validated 1- or 2-stroke key sequence.
    ///
    /// # Errors
    /// Rejects empty slices and sequences longer than [`MAX_KEY_SEQUENCE_STROKES`].
    pub fn from_strokes(strokes: &[KeyStroke]) -> eyre::Result<Self> {
        match strokes {
            [first] => Ok(Self::single(*first)),
            [first, second] => Ok(Self::chord(*first, *second)),
            [] => Err(eyre!("Key sequence cannot be empty")),
            _ => Err(eyre!(
                "Chords support at most {MAX_KEY_SEQUENCE_STROKES} keystrokes"
            )),
        }
    }

    #[must_use]
    pub const fn first(self) -> KeyStroke {
        self.first
    }

    #[must_use]
    pub const fn second(self) -> Option<KeyStroke> {
        self.second
    }

    #[must_use]
    pub const fn len(self) -> usize {
        if self.second.is_some() { 2 } else { 1 }
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        false
    }

    #[must_use]
    pub const fn is_chord(self) -> bool {
        self.second.is_some()
    }

    pub fn strokes(self) -> impl Iterator<Item = KeyStroke> {
        iter::once(self.first).chain(self.second)
    }

    /// True when `self` equals `prefix` or is a chord whose first stroke equals a single-stroke `prefix`.
    #[must_use]
    pub fn starts_with(self, prefix: Self) -> bool {
        self == prefix || (prefix.second.is_none() && self.first == prefix.first)
    }

    /// Detect exact duplicate or prefix-shadow conflicts between two sequences.
    #[must_use]
    pub fn conflicts_with(self, other: Self) -> Option<KeySequenceConflictKind> {
        if self == other {
            Some(KeySequenceConflictKind::Exact)
        } else if self.first == other.first && self.second.is_some() != other.second.is_some() {
            Some(KeySequenceConflictKind::PrefixShadow)
        } else {
            None
        }
    }

    #[must_use]
    pub fn reserved_for_clipboard(self) -> Option<KeyStroke> {
        self.strokes()
            .find(|stroke| stroke.reserved_for_clipboard())
    }
}

impl From<KeyStroke> for KeySequence {
    fn from(stroke: KeyStroke) -> Self {
        Self::single(stroke)
    }
}

fn split_stroke_tokens(raw: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut chars = raw.trim().chars().peekable();
    while let Some(ch) = chars.next() {
        if ch.is_whitespace() {
            while chars.peek().is_some_and(|next| next.is_whitespace()) {
                chars.next();
            }
            let prev_is_plus = current.ends_with('+');
            let next_is_plus = chars.peek() == Some(&'+');
            if !prev_is_plus && !next_is_plus && !current.is_empty() {
                tokens.push(mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

impl FromStr for KeySequence {
    type Err = eyre::Report;

    fn from_str(s: &str) -> eyre::Result<Self> {
        let tokens = split_stroke_tokens(s);
        match tokens.as_slice() {
            [] => Err(eyre!(
                "Unsupported key in '{s}'. Use one key combination or a two-stroke chord separated by a space"
            )),
            [first] => Ok(Self::single(first.parse()?)),
            [first, second] => Ok(Self::chord(first.parse()?, second.parse()?)),
            _ => Err(eyre!(
                "Unsupported key sequence '{s}'. Chords support at most {MAX_KEY_SEQUENCE_STROKES} keystrokes"
            )),
        }
    }
}

impl fmt::Display for KeySequence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.second {
            Some(second) => write!(f, "{} {second}", self.first),
            None => fmt::Display::fmt(&self.first, f),
        }
    }
}
