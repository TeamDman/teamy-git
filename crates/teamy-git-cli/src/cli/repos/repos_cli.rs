use super::activity::ReposActivityArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_cancellation::CancellationScope;

/// Inspect recent activity across local Git repositories.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ReposArgs {
    /// Action to perform across local repositories.
    #[facet(args::subcommand)]
    pub command: ReposCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ReposCommand {
    /// Show recent commits, uncommitted edits, and unpushed work across local Git repos.
    Activity(ReposActivityArgs),
}

impl ReposArgs {
    /// # Errors
    /// Returns argument validation, discovery, inspection, or cancellation errors.
    pub fn invoke(self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        match self.command {
            ReposCommand::Activity(args) => args.invoke(cancel),
        }
    }
}
