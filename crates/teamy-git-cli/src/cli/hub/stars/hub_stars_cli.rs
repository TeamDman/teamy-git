use super::StarsTerminal;
use super::list::HubStarsListArgs;
use super::refresh::HubStarsRefreshArgs;
use crate::cli::output::CliOutput;
use crate::paths::AppHome;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_cancellation::CancellationScope;
use teamy_git_github::stars::StarStore;

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HubStarsArgs {
    /// Interactive browser, offline query or public refresh.
    #[facet(args::subcommand)]
    pub command: HubStarsCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum HubStarsCommand {
    /// Search saved stars while checking GitHub for updates. Ctrl+R checks again, Enter prints the selected URL and Esc closes.
    /// The picker waits for quota automatically. Pipes and explicit output formats read offline.
    List(HubStarsListArgs),
    /// Reconcile public stars, resume a saved scan with --resume, or merge recent stars with --since.
    /// The terminal waits for quota automatically. Pipes and explicit output formats return after one attempt.
    Refresh(HubStarsRefreshArgs),
}

impl HubStarsArgs {
    /// # Errors
    /// Propagates argument and storage errors.
    pub async fn invoke(
        self,
        cancel: &CancellationScope,
        terminal: Option<StarsTerminal>,
    ) -> eyre::Result<CliOutput> {
        let action = match self.command {
            HubStarsCommand::List(args) => args.action()?,
            HubStarsCommand::Refresh(args) => args.action()?,
        };
        let store = StarStore::new(&AppHome::resolve()?);
        if let Some(present) = terminal {
            present(store, action, cancel).await
        } else {
            action.execute(&store, cancel).await
        }
    }
}
