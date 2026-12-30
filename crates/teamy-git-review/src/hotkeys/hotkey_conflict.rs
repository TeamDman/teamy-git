use super::ActionId;
use super::KeySequence;
use super::KeySequenceConflictKind;
use super::Scope;
use std::fmt;

/// Structured binding conflict between a candidate key sequence and an existing binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotkeyConflict {
    pub kind: KeySequenceConflictKind,
    pub existing_action: ActionId,
    pub existing_sequence: KeySequence,
    pub existing_scope: Scope,
    pub candidate_sequence: KeySequence,
}

impl HotkeyConflict {
    /// Human-readable conflict description for inline recorder warnings.
    #[must_use]
    pub fn describe(&self) -> String {
        let (_, label) = self.existing_action.display();
        let id = self.existing_action.name();
        let when = self.existing_scope.label();
        match self.kind {
            KeySequenceConflictKind::Exact => format!(
                "Exact duplicate: {} is already assigned to {label} ({id}) · When: {when}",
                self.candidate_sequence,
            ),
            KeySequenceConflictKind::PrefixShadow => {
                if self.candidate_sequence.is_chord() {
                    format!(
                        "Chord prefix conflict: {} is shadowed by {label} ({id}, {}) · When: {when}",
                        self.candidate_sequence, self.existing_sequence,
                    )
                } else {
                    format!(
                        "Chord prefix conflict: {} shadows {label} ({id}, {}) · When: {when}",
                        self.candidate_sequence, self.existing_sequence,
                    )
                }
            }
        }
    }
}

impl fmt::Display for HotkeyConflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.describe())
    }
}
