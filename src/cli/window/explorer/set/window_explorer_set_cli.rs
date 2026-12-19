use crate::cli::output::CliOutput;
use crate::cli::view::explorer::set::ExplorerOptions;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Choose one explorer setting or change the folder tree.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowExplorerSetArgs {
    /// Live window ID.
    #[facet(args::named)]
    pub window: String,
    /// Visibility, layout or folder adjustment.
    #[facet(flatten)]
    pub options: ExplorerOptions,
    /// Expected live view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl WindowExplorerSetArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        Ok(CliOutput::facet(
            client
                .configure_explorer(
                    &id,
                    self.options.action()?,
                    Revision::new(self.if_revision)?,
                )
                .await?,
        ))
    }
}
