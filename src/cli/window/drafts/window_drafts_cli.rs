use super::set::WindowDraftsSetArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
/// Control the drafts panel.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowDraftsArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: WindowDraftsCommand,
}
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum WindowDraftsCommand {
    Set(WindowDraftsSetArgs),
}
impl WindowDraftsArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            WindowDraftsCommand::Set(args) => args.invoke().await,
        }
    }
}
