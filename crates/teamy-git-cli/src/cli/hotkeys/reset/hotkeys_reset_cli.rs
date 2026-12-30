use crate::cli::output::CliOutput;
use crate::paths::AppHome;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_git_review::hotkeys::HotkeyEdit;
use teamy_git_review::hotkeys::HotkeyStore;

/// Restore defaults for --action or discard all overrides with --all.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HotkeysResetArgs {
    /// Stable action ID from hotkeys actions.
    #[facet(args::named, default)]
    pub action: Option<String>,
    /// Reset every action. Cannot be combined with --action.
    #[facet(args::named, default)]
    pub all: bool,
    /// Refuse to write unless the file still matches this revision from hotkeys list.
    #[facet(args::named, default)]
    pub if_revision: Option<String>,
}

impl HotkeysResetArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = HotkeyStore::new(&AppHome::resolve()?);
        let edit = match (self.action, self.all) {
            (Some(id), false) => HotkeyEdit::Reset(Some(id.parse()?)),
            (None, true) => HotkeyEdit::Reset(None),
            _ => {
                eyre::bail!("Specify either --action ID or --all");
            }
        };
        let snapshot = store.apply(edit, self.if_revision.as_deref())?;
        Ok(CliOutput::facet(store.report(&snapshot)).prefer_json())
    }
}
