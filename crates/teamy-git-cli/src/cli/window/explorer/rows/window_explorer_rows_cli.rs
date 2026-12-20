use crate::cli::output::CliOutput;
use crate::cli::view::explorer::rows::ExplorerPageArgs;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Inspect the live Explorer and the bounds of visible rows in capture pixels.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowExplorerRowsArgs {
    /// Live window ID.
    #[facet(args::named)]
    pub window: String,
    #[facet(flatten, default)]
    pub page: ExplorerPageArgs,
}

impl WindowExplorerRowsArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        Ok(CliOutput::facet(
            client.explorer_rows(&id, self.page.into()).await?,
        ))
    }
}
