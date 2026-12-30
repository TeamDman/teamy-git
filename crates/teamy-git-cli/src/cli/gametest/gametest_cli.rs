use super::discover::GametestDiscoverArgs;
use super::plan::GametestPlanArgs;
use super::run::GametestRunArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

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
    /// Check the reviewed source, projection, test evidence and run availability.
    Plan(GametestPlanArgs),
    /// Recheck a test plan and refuse unverified runtime dispatch.
    Run(GametestRunArgs),
}

impl GametestArgs {
    /// # Errors
    /// Returns argument, validation, and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            GametestCommand::Discover(args) => args.invoke(),
            GametestCommand::Plan(args) => args.invoke(),
            GametestCommand::Run(args) => args.invoke(),
        }
    }
}
