use crate::cli::output::CliOutput;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Select the next or previous file matching this window’s filters.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowStepArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Direction, next or previous.
    #[facet(args::named)]
    pub direction: String,
    /// View revision from window show.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl WindowStepArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let forward = match self.direction.as_str() {
            "next" => true,
            "previous" => false,
            _ => {
                eyre::bail!("--direction must be next or previous");
            }
        };
        Ok(CliOutput::facet(
            client
                .step(&id, forward, Revision::new(self.if_revision)?)
                .await?,
        ))
    }
}
