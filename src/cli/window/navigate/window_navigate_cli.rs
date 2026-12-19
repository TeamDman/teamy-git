use crate::cli::output::CliOutput;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Return to an earlier file or source line, or go forward again.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowNavigateArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Direction, back or forward.
    #[facet(args::named)]
    pub direction: String,
    /// View revision from window show.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl WindowNavigateArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let forward = match self.direction.as_str() {
            "back" => false,
            "forward" => true,
            _ => {
                eyre::bail!("--direction must be back or forward");
            }
        };
        Ok(CliOutput::facet(
            client
                .navigate(&id, forward, Revision::new(self.if_revision)?)
                .await?,
        ))
    }
}
