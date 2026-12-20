use super::focus::WindowExplorerFocusArgs;
use super::rows::WindowExplorerRowsArgs;
use super::scroll::WindowExplorerScrollArgs;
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
    /// Move keyboard focus, open a file or toggle a folder.
    Focus(WindowExplorerFocusArgs),
    /// Read live rows in display order, with viewport geometry.
    Rows(WindowExplorerRowsArgs),
    /// Scroll by a signed row count or target a file or folder.
    Scroll(WindowExplorerScrollArgs),
    /// Choose visibility, layout or a folder to expand or collapse.
    Set(WindowExplorerSetArgs),
}
impl WindowExplorerArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            WindowExplorerCommand::Focus(args) => args.invoke().await,
            WindowExplorerCommand::Scroll(args) => args.invoke().await,
            WindowExplorerCommand::Rows(args) => args.invoke().await,
            WindowExplorerCommand::Set(args) => args.invoke().await,
        }
    }
}
