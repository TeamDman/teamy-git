use super::ShellRailArg;
use crate::cli::output::CliOutput;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::ShellRailsUpdate;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Expand, horizontally collapse to icons, or vertically hide the shell navigation rails.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowRailsArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Tabs rail mode (`expanded`, `icons`, or `hidden`).
    #[facet(args::named)]
    pub tabs: Option<ShellRailArg>,
    /// Main navigation rail mode (`expanded`, `icons`, or `hidden`).
    #[facet(args::named)]
    pub main: Option<ShellRailArg>,
    /// Resource navigation rail mode (`expanded`, `icons`, or `hidden`).
    #[facet(args::named)]
    pub resource: Option<ShellRailArg>,
}

impl WindowRailsArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        if self.tabs.is_none() && self.main.is_none() && self.resource.is_none() {
            eyre::bail!("Specify at least one of --tabs, --main, or --resource.");
        }
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let update = ShellRailsUpdate {
            tabs: self.tabs.map(Into::into),
            main: self.main.map(Into::into),
            resource: self.resource.map(Into::into),
        };
        Ok(CliOutput::facet(client.set_rails(&id, update).await?))
    }
}
