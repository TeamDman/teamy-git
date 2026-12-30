//! Typed, application-owned shortcuts. Both presentation layers use this catalog,
//! the same validated override model and one revision-guarded store.
//!
//! The key-stroke, key-sequence, pending-chord dispatcher, and key-sequence recorder
//! types are deliberately independent of [`ActionId`] and `egui` so they can be lifted
//! directly into `cloud_terrastodon_ui_shell`.
mod action_id;
mod chord_dispatch_outcome;
mod chord_dispatcher;
mod english;
mod hotkey_conflict;
mod hotkey_registry;
mod hotkey_store;
mod key_modifiers_state;
mod key_sequence;
mod key_sequence_conflict_kind;
mod key_sequence_recorder;
mod key_stroke;
mod pending_chord;
mod recorder_escape_action;
mod scope;
pub use action_id::ACTIONS;
pub use action_id::ActionId;
pub use action_id::ActionSpec;
pub use action_id::ReviewAction;
pub use action_id::ShellAction;
pub use chord_dispatch_outcome::ChordDispatchOutcome;
pub use chord_dispatcher::ChordDispatcher;
pub use hotkey_conflict::HotkeyConflict;
pub use hotkey_registry::ActionInfo;
pub use hotkey_registry::HotkeyEdit;
pub use hotkey_registry::HotkeyFile;
pub use hotkey_registry::HotkeyRegistry;
pub use hotkey_registry::Override;
pub use hotkey_store::HotkeyReport;
pub use hotkey_store::HotkeySnapshot;
pub use hotkey_store::HotkeySource;
pub use hotkey_store::HotkeyStore;
pub use key_modifiers_state::KeyModifiersState;
pub use key_sequence::KeySequence;
pub use key_sequence::MAX_KEY_SEQUENCE_STROKES;
pub use key_sequence_conflict_kind::KeySequenceConflictKind;
pub use key_sequence_recorder::KeySequenceRecorder;
pub use key_stroke::KEY_NAMES;
pub use key_stroke::KeyStroke;
pub use pending_chord::DEFAULT_CHORD_TIMEOUT;
pub use pending_chord::PendingChord;
pub use recorder_escape_action::RecorderEscapeAction;
pub use scope::HotkeyContext;
pub use scope::Scope;
#[cfg(test)]
mod tests;
