use super::stars::HubStarsArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_cancellation::CancellationScope;

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HubArgs {
    /// Public GitHub resource.
    #[facet(args::subcommand)]
    pub command: HubCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum HubCommand {
    /// List saved public stars or explicitly refresh them from GitHub.
    Stars(HubStarsArgs),
}

impl HubArgs {
    /// # Errors
    /// Propagates catalog and request errors.
    pub async fn invoke(self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        match self.command {
            HubCommand::Stars(args) => args.invoke(cancel).await,
        }
    }
}
