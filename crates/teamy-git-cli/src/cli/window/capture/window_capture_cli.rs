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
    /// Omit hover tooltips from this frame. Open menus and dialogs stay visible.
    #[facet(args::named, default)]
    pub no_tooltips: bool,
}

impl WindowCaptureArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let path = Path::new(&self.out);
        let capture = if self.no_tooltips {
            client.capture_window_without_tooltips(&id, path).await?
        } else {
            client.capture_window(&id, path).await?
        };
        Ok(CliOutput::facet(capture))
    }
}
