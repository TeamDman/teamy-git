use super::browse::RepoBrowseArgs;
use super::inspect::RepoInspectArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Browse and inspect local repositories.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct RepoArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: RepoCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum RepoCommand {
    /// List folders and Git markers one level below a path.
    Browse(RepoBrowseArgs),
    /// List branches, tags and a page of first-parent commits.
    Inspect(RepoInspectArgs),
}

impl RepoArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            RepoCommand::Browse(args) => args.invoke(),
            RepoCommand::Inspect(args) => args.invoke(),
        }
    }
}
