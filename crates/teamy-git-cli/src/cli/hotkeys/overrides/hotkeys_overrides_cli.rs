use crate::cli::output::CliOutput;
use crate::paths::AppHome;
use arbitrary::Arbitrary;
use facet::Facet;
use teamy_git_review::hotkeys::HotkeyStore;

/// Print the validated user keybindings JSON.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HotkeysOverridesArgs;

impl HotkeysOverridesArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = HotkeyStore::new(&AppHome::resolve()?);
        Ok(CliOutput::facet(store.load()?.registry.file()).prefer_json())
    }
}
