use super::set::ViewExplorerSetArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Control the file explorer.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewExplorerArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: ViewExplorerCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ViewExplorerCommand {
    /// Choose visibility, layout or a folder to expand or collapse.
    Set(ViewExplorerSetArgs),
}

impl ViewExplorerArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            ViewExplorerCommand::Set(args) => args.invoke(),
        }
    }
}
