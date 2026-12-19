use super::add::WorkspaceAddArgs;
use super::list::WorkspaceListArgs;
use super::remove::WorkspaceRemoveArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Manage saved project folders.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WorkspaceArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: WorkspaceCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum WorkspaceCommand {
    /// List saved workspace roots.
    List(WorkspaceListArgs),
    /// Add one or more folders to the workspace.
    Add(WorkspaceAddArgs),
    /// Forget folders without changing their contents.
    Remove(WorkspaceRemoveArgs),
}

impl WorkspaceArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            WorkspaceCommand::List(args) => args.invoke(),
            WorkspaceCommand::Add(args) => args.invoke(),
            WorkspaceCommand::Remove(args) => args.invoke(),
        }
    }
}
