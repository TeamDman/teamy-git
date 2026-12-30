use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use teamy_git_review::hotkeys::ActionInfo;
use teamy_git_review::hotkeys::HotkeyRegistry;
use teamy_git_review::hotkeys::KEY_NAMES;

#[derive(Debug, Facet)]
struct Catalog {
    actions: Vec<ActionInfo>,
    supported_keys: Vec<String>,
}

/// List stable action IDs, current labels, contexts and supported keys.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HotkeysActionsArgs;

impl HotkeysActionsArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        Ok(CliOutput::facet(Catalog {
            actions: HotkeyRegistry::default().actions(),
            supported_keys: KEY_NAMES.iter().map(|key| (*key).to_owned()).collect(),
        })
        .prefer_json())
    }
}
