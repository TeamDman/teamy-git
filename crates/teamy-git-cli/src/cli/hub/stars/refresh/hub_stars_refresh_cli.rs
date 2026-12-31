use crate::cli::hub::stars::StarAction;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_git_github::stars::StarQuery;

/// Read public GitHub stars anonymously and return a refresh receipt.
/// Full scans reconcile membership. Partial scans keep unobserved records.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HubStarsRefreshArgs {
    /// Public login. Overrides hub user set or the last successfully refreshed login.
    #[facet(args::named)]
    pub user: Option<String>,
    /// Inclusive star time, as a duration such as 24h or an RFC 3339 timestamp. Omitting it requests a full scan.
    #[facet(args::named)]
    pub since: Option<String>,
    /// Re-read and verify every page of a saved full pass after a quota reset. Cannot be combined with --since.
    #[facet(args::named, default)]
    pub resume: bool,
    /// Limit logical pages to 1–100 (default 100). Reaching the limit early fails without publishing.
    #[facet(args::named)]
    pub max_pages: Option<u32>,
}

impl HubStarsRefreshArgs {
    /// # Errors
    /// Rejects invalid logins, cutoffs and incompatible flags.
    pub fn action(self) -> eyre::Result<StarAction> {
        eyre::ensure!(
            !self.resume || self.since.is_none(),
            "--resume cannot be combined with --since"
        );
        Ok(StarAction::Refresh {
            query: StarQuery::new(self.user.as_deref(), self.since.as_deref())?,
            max_pages: self.max_pages,
            resume: self.resume,
        })
    }
}
