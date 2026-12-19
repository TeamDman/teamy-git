use crate::cli::output::CliOutput;
use crate::cli::view::layout::set::LayoutSettingsArgs;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Set preferred pane sizes as percentages of the available space.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowLayoutSetArgs {
    /// Live window ID.
    #[facet(args::named)]
    pub window: String,
    /// Choose which panes to resize.
    #[facet(flatten)]
    pub options: LayoutSettingsArgs,
    /// Expected live view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl WindowLayoutSetArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        Ok(CliOutput::facet(
            client
                .set_layout(
                    &id,
                    self.options.update()?,
                    Revision::new(self.if_revision)?,
                )
                .await?,
        ))
    }
}
