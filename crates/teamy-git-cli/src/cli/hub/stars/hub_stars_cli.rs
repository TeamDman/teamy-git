use super::list::HubStarsListArgs;
use super::refresh::HubStarsRefreshArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_cancellation::CancellationScope;

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HubStarsArgs {
    /// Local query or public refresh.
    #[facet(args::subcommand)]
    pub command: HubStarsCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum HubStarsCommand {
    /// Read saved stars offline as text, JSON with coverage or CSV rows.
    List(HubStarsListArgs),
    /// Refresh public stars, resume a saved full scan with --resume, or merge recent stars with --since.
    Refresh(HubStarsRefreshArgs),
}

impl HubStarsArgs {
    /// # Errors
    /// Propagates argument and storage errors.
    pub async fn invoke(self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        match self.command {
            HubStarsCommand::List(args) => args.invoke(),
            HubStarsCommand::Refresh(args) => args.invoke(cancel).await,
        }
    }
}
