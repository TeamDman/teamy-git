use crate::cli::output::CliOutput;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::gui::ReviewGuiLauncher;
use crate::paths::AppHome;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use tokio::task::block_in_place;

/// Open a saved review view in a native window.
#[derive(Arbitrary, Debug, Default, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct GuiArgs {
    /// Saved session ID. Omit to open the latest saved session or the session launcher.
    #[facet(args::named)]
    pub session: Option<String>,
    /// View ID. Requires --session and defaults to default.
    #[facet(args::named)]
    pub view: Option<String>,
}

impl GuiArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        if self.session.is_none() && self.view.is_some() {
            eyre::bail!("--view requires --session");
        }
        let session_id = self.session.map(SessionId::parse).transpose()?;
        let view_id = self.view.map(ViewId::parse).transpose()?;
        block_in_place(|| ReviewGuiLauncher::run(AppHome::resolve()?, session_id, view_id))?;
        Ok(CliOutput::none())
    }
}
