use crate::cli::output::CliOutput;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use std::path::Path;

/// Save a PNG without overwriting existing files.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowCaptureArgs {
    /// Live window ID.
    #[facet(args::named)]
    pub window: String,
    /// New PNG output path.
    #[facet(args::named)]
    pub out: String,
}

impl WindowCaptureArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        Ok(CliOutput::facet(
            client.capture_window(&id, Path::new(&self.out)).await?,
        ))
    }
}
