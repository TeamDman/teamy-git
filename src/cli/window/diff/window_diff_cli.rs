use super::expand::WindowDiffExpandArgs;
use super::set::WindowDiffSetArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
/// Control source diff presentation.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowDiffArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: WindowDiffCommand,
}
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum WindowDiffCommand {
    /// Show the hidden run of unchanged lines containing one head line.
    Expand(WindowDiffExpandArgs),
    /// Choose the source layout or unchanged context.
    Set(WindowDiffSetArgs),
}
impl WindowDiffArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            WindowDiffCommand::Expand(args) => args.invoke().await,
            WindowDiffCommand::Set(args) => args.invoke().await,
        }
    }
}
