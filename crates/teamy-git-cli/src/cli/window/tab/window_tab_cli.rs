use crate::cli::output::CliOutput;
use crate::domain::Revision;
use crate::domain::TabAction;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Cycle or close file tabs without modifying drafts.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowTabArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// One of next, previous, preview, keep, close, close-others or close-all.
    #[facet(args::named)]
    pub action: String,
    /// Target of preview, keep, close or close-others (default is the selected tab).
    #[facet(args::named)]
    pub path: Option<String>,
    /// Expected view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl WindowTabArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;

        Ok(CliOutput::facet(
            client
                .tab(
                    &id,
                    TabAction::parse(&self.action, self.path)?,
                    Revision::new(self.if_revision)?,
                )
                .await?,
        ))
    }
}
