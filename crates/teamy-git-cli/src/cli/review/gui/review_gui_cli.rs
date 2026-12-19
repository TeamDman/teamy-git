use crate::CliHost;
use crate::cli::gui::GuiArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Open a saved review view in a native window.
#[derive(Arbitrary, Debug, Default, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ReviewGuiArgs {
    /// Saved session ID. Omit to open the latest saved session or the session launcher.
    #[facet(args::named)]
    pub session: Option<String>,
    /// View ID. Requires --session and defaults to default.
    #[facet(args::named)]
    pub view: Option<String>,
}

impl ReviewGuiArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self, host: &CliHost) -> eyre::Result<CliOutput> {
        GuiArgs {
            session: self.session,
            view: self.view,
        }
        .invoke(host)
    }
}
