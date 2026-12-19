use crate::cli::output::CliOutput;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Resize the live window in logical points and wait for its new viewport.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowResizeArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Inner width in logical points.
    #[facet(args::named)]
    pub width: u16,
    /// Inner height in logical points.
    #[facet(args::named)]
    pub height: u16,
}

impl WindowResizeArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;

        Ok(CliOutput::facet(
            client.resize(&id, self.width, self.height).await?,
        ))
    }
}
