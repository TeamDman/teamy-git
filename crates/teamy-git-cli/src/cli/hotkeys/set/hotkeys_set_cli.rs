use crate::cli::output::CliOutput;
use crate::paths::AppHome;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_git_review::hotkeys::HotkeyEdit;
use teamy_git_review::hotkeys::HotkeyStore;

/// Replace every binding for an action, or change just --replace.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HotkeysSetArgs {
    /// Stable action ID from hotkeys actions.
    #[facet(args::named)]
    pub action: String,
    /// Key combination or two-stroke chord such as Ctrl+Shift+J or "Ctrl+K Ctrl+S".
    #[facet(args::named)]
    pub key: String,
    /// Change only this existing key, preserving any alternates.
    #[facet(args::named, default)]
    pub replace: Option<String>,
    /// Refuse to write unless the file still matches this revision from hotkeys list.
    #[facet(args::named, default)]
    pub if_revision: Option<String>,
}

impl HotkeysSetArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = HotkeyStore::new(&AppHome::resolve()?);
        let edit = match self.replace {
            Some(old) => HotkeyEdit::Change(self.action.parse()?, old.parse()?, self.key.parse()?),
            None => HotkeyEdit::Set(self.action.parse()?, self.key.parse()?),
        };
        let snapshot = store.apply(edit, self.if_revision.as_deref())?;
        Ok(CliOutput::facet(store.report(&snapshot)).prefer_json())
    }
}
