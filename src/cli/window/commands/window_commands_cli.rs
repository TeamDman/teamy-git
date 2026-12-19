use crate::cli::output::CliOutput;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Show and filter the command palette for the current screen, or dismiss it.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowCommandsArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Filter by command name, CLI spelling or shortcut.
    #[facet(args::named)]
    pub query: Option<String>,
    /// Return to the current screen.
    #[facet(args::named, default)]
    pub dismiss: bool,
}

impl WindowCommandsArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        eyre::ensure!(
            !self.dismiss || self.query.is_none(),
            "Use either --query or --dismiss."
        );
        let query = (!self.dismiss).then(|| self.query.unwrap_or_default());
        Ok(CliOutput::facet(client.commands(&id, query).await?))
    }
}
