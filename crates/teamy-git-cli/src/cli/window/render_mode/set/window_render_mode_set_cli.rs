use crate::cli::output::CliOutput;
use crate::domain::RenderMode;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
/// Set the document render mode.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowRenderModeSetArgs {
    /// Live window ID.
    #[facet(args::named)]
    pub window: String,
    /// Document mode (rendered-markdown, plain-source or split-markdown).
    #[facet(args::named)]
    pub mode: RenderMode,
    /// Expected live view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl WindowRenderModeSetArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        Ok(CliOutput::facet(
            client
                .set_render_mode(&id, self.mode, Revision::new(self.if_revision)?)
                .await?,
        ))
    }
}
