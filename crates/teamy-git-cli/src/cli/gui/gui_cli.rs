use crate::CliHost;
use crate::cli::output::CliOutput;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::paths::AppHome;
use crate::window_ipc::HeadlessOptions;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use tokio::task::block_in_place;

/// Open the launcher or a saved review.
#[derive(Arbitrary, Debug, Default, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct GuiArgs {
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

impl GuiArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self, host: &CliHost) -> eyre::Result<CliOutput> {
        if self.session.is_none() && self.view.is_some() {
            eyre::bail!("--view requires --session");
        }
        let session_id = self.session.map(SessionId::parse).transpose()?;
        let view_id = self.view.map(ViewId::parse).transpose()?;
        let display = HeadlessOptions::resolve(self.headless, self.scale_percent)
            .map_err(eyre::Report::msg)?;
        block_in_place(|| (host.open_window)(AppHome::resolve()?, session_id, view_id, display))?;
        Ok(CliOutput::none())
    }
}
