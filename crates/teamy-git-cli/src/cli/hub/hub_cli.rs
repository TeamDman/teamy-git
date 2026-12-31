use super::stars::HubStarsArgs;
use super::stars::StarsTerminal;
use super::user::HubUserArgs;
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
    /// Set or show the default public GitHub login.
    User(HubUserArgs),
    /// Browse, search and refresh public stars.
    Stars(HubStarsArgs),
}

impl HubArgs {
    /// # Errors
    /// Propagates catalog and request errors.
    pub async fn invoke(
        self,
        cancel: &CancellationScope,
        terminal: Option<StarsTerminal>,
    ) -> eyre::Result<CliOutput> {
        match self.command {
            HubCommand::User(args) => args.invoke().await,
            HubCommand::Stars(args) => args.invoke(cancel, terminal).await,
        }
    }
}
