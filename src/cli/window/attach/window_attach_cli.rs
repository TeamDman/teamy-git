use crate::cli::output::CliOutput;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Open a saved review in an existing window.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowAttachArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// Saved view ID. Defaults to the default view, or first available.
    #[facet(args::named)]
    pub view: Option<String>,
}

impl WindowAttachArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;

        Ok(CliOutput::facet(
            client
                .attach(
                    &id,
                    SessionId::parse(self.session)?,
                    self.view.map(ViewId::parse).transpose()?,
                )
                .await?,
        ))
    }
}
