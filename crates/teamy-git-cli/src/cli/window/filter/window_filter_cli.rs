use crate::cli::files::FileFilterArgs;
use crate::cli::output::CliOutput;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Filter the live changed files list. Omit the options to clear the filter.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowFilterArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    #[facet(flatten, default)]
    pub filter: FileFilterArgs,
}

impl WindowFilterArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;

        Ok(CliOutput::facet(
            client.set_filter(&id, self.filter.into()).await?,
        ))
    }
}
