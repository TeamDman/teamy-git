use super::KeyModifiersState;
use super::KeySequence;
use super::KeyStroke;
use super::RecorderEscapeAction;

/// App-agnostic state machine for live single-stroke and two-stroke chord recording.
///
/// Designed to power both modal shortcut editors (pausing once 2 strokes are recorded)
/// and record-to-search filters (starting fresh when a 3rd stroke is pressed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeySequenceRecorder {
    recording: bool,
    sequence: Option<KeySequence>,
    held_modifiers: KeyModifiersState,
    restart_when_full: bool,
    error: Option<String>,
}

impl KeySequenceRecorder {
    /// Create a recorder for editing a binding: starts listening immediately and pauses
    /// after 2 strokes until cleared or restarted.
    #[must_use]
    pub const fn new_editor() -> Self {
        Self {
            recording: true,
            sequence: None,
            held_modifiers: KeyModifiersState::NONE,
            restart_when_full: false,
            error: None,
        }
    }

    /// Create a recorder for filtering/searching bindings: starts inactive and begins
    /// a fresh 1-stroke search if a 3rd stroke is pressed after a 2-stroke chord.
    #[must_use]
    pub const fn new_search() -> Self {
        Self {
            recording: false,
            sequence: None,
            held_modifiers: KeyModifiersState::NONE,
            restart_when_full: true,
            error: None,
        }
    }

    #[must_use]
    pub const fn is_recording(&self) -> bool {
        self.recording
    }

    #[must_use]
    pub const fn sequence(&self) -> Option<KeySequence> {
        self.sequence
    }

    #[must_use]
    pub const fn held_modifiers(&self) -> KeyModifiersState {
        self.held_modifiers
    }

    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    #[must_use]
    pub const fn is_full(&self) -> bool {
        matches!(self.sequence, Some(seq) if seq.is_chord())
    }

    pub fn start(&mut self) {
        self.recording = true;
        self.error = None;
    }

    pub fn restart(&mut self) {
        self.sequence = None;
        self.error = None;
        self.recording = true;
    }

    pub fn stop(&mut self) {
        self.recording = false;
        self.held_modifiers = KeyModifiersState::NONE;
    }

    pub fn clear(&mut self) {
        self.sequence = None;
        self.error = None;
    }

    pub fn set_held_modifiers(&mut self, modifiers: KeyModifiersState) {
        self.held_modifiers = if self.recording {
            modifiers
        } else {
            KeyModifiersState::NONE
        };
    }

    pub fn set_error(&mut self, message: impl Into<String>) {
        self.error = Some(message.into());
    }

    /// Record one pressed logical stroke. Returns `true` when the sequence changed.
    pub fn record_stroke(&mut self, stroke: KeyStroke) -> bool {
        if !self.recording {
            return false;
        }
        self.error = None;
        match self.sequence {
            None => {
                self.sequence = Some(KeySequence::single(stroke));
                true
            }
            Some(existing) if !existing.is_chord() => {
                self.sequence = Some(KeySequence::chord(existing.first(), stroke));
                if !self.restart_when_full {
                    self.recording = false;
                    self.held_modifiers = KeyModifiersState::NONE;
                }
                true
            }
            Some(_) if self.restart_when_full => {
                self.sequence = Some(KeySequence::single(stroke));
                true
            }
            Some(_) => false,
        }
    }

    /// Two-step Escape for modal recorders: clears recorded content first, cancels when empty.
    pub fn handle_escape(&mut self) -> RecorderEscapeAction {
        if self.sequence.is_some() || self.error.is_some() {
            self.restart();
            RecorderEscapeAction::Cleared
        } else {
            self.stop();
            RecorderEscapeAction::Cancelled
        }
    }
}
