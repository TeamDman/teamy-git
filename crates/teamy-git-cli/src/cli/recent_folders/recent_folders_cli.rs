use super::add::RecentFoldersAddArgs;
use super::list::RecentFoldersListArgs;
use super::remove::RecentFoldersRemoveArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct RecentFoldersArgs {
    #[facet(args::subcommand)]
    pub command: RecentFoldersCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum RecentFoldersCommand {
    /// List folder paths displayed in the launcher.
    List(RecentFoldersListArgs),
    /// Add or restore folders to the recent list.
    Add(RecentFoldersAddArgs),
    /// Forget folders without deleting any files.
    Remove(RecentFoldersRemoveArgs),
}

impl RecentFoldersArgs {
    /// # Errors
    /// Propagates local metadata and validation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            RecentFoldersCommand::List(args) => args.invoke(),
            RecentFoldersCommand::Add(args) => args.invoke(),
            RecentFoldersCommand::Remove(args) => args.invoke(),
        }
    }
}
