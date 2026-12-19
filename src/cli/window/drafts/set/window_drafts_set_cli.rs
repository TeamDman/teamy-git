use crate::cli::output::CliOutput;
use crate::cli::view::explorer::set::ExplorerVisibilityArg;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Show or hide the drafts panel.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowDraftsSetArgs {
    /// Live window ID.
    #[facet(args::named)]
    pub window: String,
    /// Drafts panel visibility (show or hide).
    #[facet(args::named)]
    pub visibility: ExplorerVisibilityArg,
    /// Expected live view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl WindowDraftsSetArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        Ok(CliOutput::facet(
            client
                .set_drafts_visible(
                    &id,
                    matches!(self.visibility, ExplorerVisibilityArg::Show),
                    Revision::new(self.if_revision)?,
                )
                .await?,
        ))
    }
}
