//! Typed, application-owned shortcuts. Both presentation layers use this catalog,
//! the same validated override model and one revision-guarded store.
mod action_id;
mod chord;
mod english;
mod hotkey_registry;
mod hotkey_store;
mod scope;
pub use action_id::ACTIONS;
pub use action_id::ActionId;
pub use action_id::ActionSpec;
pub use action_id::ReviewAction;
pub use action_id::ShellAction;
pub use chord::Chord;
pub use chord::KEY_NAMES;
pub use hotkey_registry::ActionInfo;
pub use hotkey_registry::HotkeyEdit;
pub use hotkey_registry::HotkeyFile;
pub use hotkey_registry::HotkeyRegistry;
pub use hotkey_registry::Override;
pub use hotkey_store::HotkeyReport;
pub use hotkey_store::HotkeySnapshot;
pub use hotkey_store::HotkeySource;
pub use hotkey_store::HotkeyStore;
pub use scope::HotkeyContext;
pub use scope::Scope;
#[cfg(test)]
mod tests;
