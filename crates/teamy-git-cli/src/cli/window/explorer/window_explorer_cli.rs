use super::rows::WindowExplorerRowsArgs;
use super::set::WindowExplorerSetArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
/// Control the file explorer.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowExplorerArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: WindowExplorerCommand,
}
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum WindowExplorerCommand {
    /// Read live rows in display order, with viewport geometry.
    Rows(WindowExplorerRowsArgs),
    /// Choose visibility, layout or a folder to expand or collapse.
    Set(WindowExplorerSetArgs),
}
impl WindowExplorerArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            WindowExplorerCommand::Rows(args) => args.invoke().await,
            WindowExplorerCommand::Set(args) => args.invoke().await,
        }
    }
}
