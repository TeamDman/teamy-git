use teamy_git_review::hotkeys::KeyModifiersState;
use teamy_git_review::hotkeys::KeySequence;
use teamy_git_review::hotkeys::KeySequenceRecorder;
use teamy_git_review::hotkeys::KeyStroke;

/// Reusable record-to-search state machine that syncs recorded shortcuts into a
/// table's search text while applying exact/prefix shortcut filtering.
#[derive(Clone, Debug)]
pub(super) struct HotkeySearchRecorder {
    recorder: KeySequenceRecorder,
    pending_table_sync: Option<String>,
    applied_search_text: Option<String>,
    active_filter: Option<KeySequence>,
}

impl Default for HotkeySearchRecorder {
    fn default() -> Self {
        Self {
            recorder: KeySequenceRecorder::new_search(),
            pending_table_sync: None,
            applied_search_text: None,
            active_filter: None,
        }
    }
}

impl HotkeySearchRecorder {
    #[must_use]
    pub const fn is_recording(&self) -> bool {
        self.recorder.is_recording()
    }

    #[must_use]
    pub const fn held_modifiers(&self) -> KeyModifiersState {
        self.recorder.held_modifiers()
    }

    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.recorder.error()
    }

    #[must_use]
    pub const fn active_filter_sequence(&self) -> Option<KeySequence> {
        self.active_filter
    }

    /// Begin recording keys for search. Resets the stroke accumulator so the next
    /// key pressed starts stroke 1 cleanly without wiping any visible filter yet.
    pub fn start(&mut self) {
        self.recorder.restart();
    }

    /// Exit recording mode while keeping any currently applied shortcut filter active.
    pub fn stop(&mut self) {
        self.recorder.stop();
    }

    /// Clear both the recorded shortcut filter and the synced table search string.
    pub fn clear(&mut self) {
        self.recorder.clear();
        self.active_filter = None;
        self.applied_search_text = None;
        self.pending_table_sync = Some(String::new());
    }

    pub fn set_held_modifiers(&mut self, modifiers: KeyModifiersState) {
        self.recorder.set_held_modifiers(modifiers);
    }

    pub fn set_error(&mut self, message: impl Into<String>) {
        self.recorder.set_error(message);
    }

    /// Record one logical keystroke into the search filter and queue table text sync.
    pub fn record_stroke(&mut self, stroke: KeyStroke) {
        if self.recorder.record_stroke(stroke)
            && let Some(sequence) = self.recorder.sequence()
        {
            let text = sequence.to_string();
            self.active_filter = Some(sequence);
            self.applied_search_text = Some(text.clone());
            self.pending_table_sync = Some(text);
        }
    }

    /// Synchronize recorded text into the table's search box, or drop the structured
    /// shortcut filter if the user manually edited or cleared the search box.
    pub fn sync_with_table(&mut self, current_table_search: &str) -> Option<String> {
        if let Some(sync_text) = self.pending_table_sync.take() {
            if sync_text.is_empty() {
                self.applied_search_text = None;
                self.active_filter = None;
            } else {
                self.applied_search_text = Some(sync_text.clone());
            }
            return Some(sync_text);
        }
        if let Some(applied) = &self.applied_search_text
            && applied != current_table_search
        {
            self.applied_search_text = None;
            self.active_filter = None;
            self.recorder.clear();
        }
        None
    }

    /// Return `true` when `shortcut` matches the currently active recorded shortcut filter.
    /// When no recorded shortcut filter is active, every row passes so normal text search applies.
    #[must_use]
    pub fn matches_shortcut(&self, shortcut: Option<KeySequence>) -> bool {
        let Some(filter) = self.active_filter else {
            return true;
        };
        shortcut.is_some_and(|sequence| sequence.starts_with(filter))
    }
}
