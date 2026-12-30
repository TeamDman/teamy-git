use teamy_git_review::hotkeys::ActionId;
use teamy_git_review::hotkeys::HotkeyEdit;
use teamy_git_review::hotkeys::KeySequence;
use teamy_git_review::hotkeys::KeySequenceRecorder;

/// Active modal shortcut-recording session for one action.
#[derive(Clone, Debug)]
pub(super) struct HotkeyCapture {
    pub action: ActionId,
    pub original: Option<KeySequence>,
    pub recorder: KeySequenceRecorder,
    pub revision: String,
}

impl HotkeyCapture {
    #[must_use]
    pub fn new(action: ActionId, original: Option<KeySequence>, revision: String) -> Self {
        Self {
            action,
            original,
            recorder: KeySequenceRecorder::new_editor(),
            revision,
        }
    }

    #[must_use]
    pub const fn recorded(&self) -> Option<KeySequence> {
        self.recorder.sequence()
    }

    #[must_use]
    pub fn edit(&self) -> Option<HotkeyEdit> {
        let key = self.recorded()?;
        Some(match self.original {
            Some(old) => HotkeyEdit::Change(self.action, old, key),
            None => HotkeyEdit::Add(self.action, key),
        })
    }
}
