use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use teamy_git_review::hotkeys::HotkeyRegistry;

/// Show built-in bindings without reading user overrides.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HotkeysDefaultsArgs;

impl HotkeysDefaultsArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        Ok(CliOutput::facet(HotkeyRegistry::default().actions()).prefer_json())
    }
}
