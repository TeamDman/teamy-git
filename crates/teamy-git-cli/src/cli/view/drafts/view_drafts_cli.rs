use super::set::ViewDraftsSetArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Control the drafts panel.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewDraftsArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: ViewDraftsCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ViewDraftsCommand {
    /// Show or hide the drafts panel.
    Set(ViewDraftsSetArgs),
}

impl ViewDraftsArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            ViewDraftsCommand::Set(args) => args.invoke(),
        }
    }
}
