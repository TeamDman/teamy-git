use crate::cli::output::CliOutput;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Open the visible launcher form in this window and wait for the review.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowSubmitArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Cancel a folder batch or JAR comparison before it starts saving reviews.
    #[facet(args::named, default)]
    pub cancel: bool,
}

impl WindowSubmitArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;

        let result = if self.cancel {
            client.cancel_batch(&id).await?
        } else {
            client.submit(&id).await?
        };
        Ok(CliOutput::facet(result))
    }
}
