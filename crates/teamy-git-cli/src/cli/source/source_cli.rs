use super::propose::SourceProposeArgs;
use crate::CliHost;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Inspect source locations.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct SourceArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: SourceCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum SourceCommand {
    /// Propose a clone destination without creating files or contacting the remote.
    Propose(SourceProposeArgs),
}

impl SourceArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self, host: &CliHost) -> eyre::Result<CliOutput> {
        match self.command {
            SourceCommand::Propose(args) => args.invoke(host),
        }
    }
}
