use crate::cli::output::CliOutput;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Refresh recent reviews or reload the attached session and view from disk.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowReloadArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
}

impl WindowReloadArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;

        Ok(CliOutput::facet(client.reload(&id).await?))
    }
}
