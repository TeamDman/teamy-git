use crate::cli::output::CliOutput;
use crate::cli::view::diff::set::DiffSettingsArgs;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Set the source layout, word wrap or surrounding context.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowDiffSetArgs {
    /// Live window ID.
    #[facet(args::named)]
    pub window: String,
    /// Choose which source settings to update.
    #[facet(flatten)]
    pub options: DiffSettingsArgs,
    /// Expected live view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl WindowDiffSetArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        Ok(CliOutput::facet(
            client
                .set_diff(
                    &id,
                    self.options.update()?,
                    Revision::new(self.if_revision)?,
                )
                .await?,
        ))
    }
}
