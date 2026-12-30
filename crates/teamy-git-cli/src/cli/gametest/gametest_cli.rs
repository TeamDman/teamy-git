use super::discover::GametestDiscoverArgs;
use super::plan::GametestPlanArgs;
use super::run::GametestRunArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_cancellation::CancellationScope;

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct GametestArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: GametestCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum GametestCommand {
    /// Discover SFM test candidates for one pinned, updated Java file.
    Discover(GametestDiscoverArgs),
    /// Plan an SFM `GameTest` run and show the exact `sfm game-test` command.
    Plan(GametestPlanArgs),
    /// Run SFM `GameTests` via `sfm game-test` (headless server by default).
    Run(GametestRunArgs),
}

impl GametestArgs {
    /// # Errors
    /// Returns argument, validation, and operation errors.
    pub fn invoke(self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        match self.command {
            GametestCommand::Discover(args) => args.invoke(),
            GametestCommand::Plan(args) => args.invoke(),
            GametestCommand::Run(args) => args.invoke(cancel),
        }
    }
}
