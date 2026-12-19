use super::set::WindowRenderModeSetArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
/// Control document rendering.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowRenderModeArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: WindowRenderModeCommand,
}
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum WindowRenderModeCommand {
    Set(WindowRenderModeSetArgs),
}
impl WindowRenderModeArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            WindowRenderModeCommand::Set(args) => args.invoke().await,
        }
    }
}
