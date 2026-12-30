use crate::cli::output::CliOutput;
use crate::paths::AppHome;
use arbitrary::Arbitrary;
use facet::Facet;
use teamy_git_review::hotkeys::HotkeyStore;

/// Show effective bindings, origins, configuration path and revision.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HotkeysListArgs;

impl HotkeysListArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = HotkeyStore::new(&AppHome::resolve()?);
        Ok(CliOutput::facet(store.report(&store.load()?)).prefer_json())
    }
}
