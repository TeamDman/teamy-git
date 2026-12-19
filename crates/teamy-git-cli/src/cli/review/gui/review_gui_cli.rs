use crate::CliHost;
use crate::cli::gui::GuiArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Open the launcher or a saved review.
#[derive(Arbitrary, Debug, Default, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ReviewGuiArgs {
    /// Run the same GUI over window IPC without opening a native window. Close with window close.
    #[facet(args::named, default)]
    pub headless: bool,
    /// Headless display scaling, 100 to 400 percent. Defaults to 100.
    #[facet(args::named)]
    pub scale_percent: Option<u16>,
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
            headless: self.headless,
            scale_percent: self.scale_percent,
        }
        .invoke(host)
    }
}
