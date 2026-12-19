use super::set::WindowLayoutSetArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
/// Control the sizes of the reading panes.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowLayoutArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: WindowLayoutCommand,
}
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum WindowLayoutCommand {
    /// Set or reset the preferred pane sizes.
    Set(WindowLayoutSetArgs),
}
impl WindowLayoutArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            WindowLayoutCommand::Set(args) => args.invoke().await,
        }
    }
}
