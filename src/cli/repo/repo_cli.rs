use super::browse::RepoBrowseArgs;
use super::inspect::RepoInspectArgs;
use super::list::RepoListArgs;
use super::pulls::RepoPullsArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_cancellation::CancellationScope;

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
    /// List open GitHub pull requests for a public owner/repository.
    Pulls(RepoPullsArgs),
    /// List local checkout candidates without reading history.
    List(RepoListArgs),
    /// List folders and Git markers one level below a path.
    Browse(RepoBrowseArgs),
    /// List branches, tags and a page of first-parent commits.
    Inspect(RepoInspectArgs),
}

impl RepoArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        match self.command {
            RepoCommand::Pulls(args) => args.invoke().await,
            RepoCommand::List(args) => args.invoke(cancel),
            RepoCommand::Browse(args) => args.invoke(),
            RepoCommand::Inspect(args) => args.invoke(),
        }
    }
}
