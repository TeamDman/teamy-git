use crate::cli::hub::stars::StarAction;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_git_github::stars::StarQuery;

/// Browse public stars in a terminal and press Ctrl+R to check for changes. Explicit formats and pipes read offline.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HubStarsListArgs {
    /// Overrides hub user set or the last successfully refreshed login.
    #[facet(args::named)]
    pub user: Option<String>,
    /// Inclusive star time, as a duration such as 7d or an RFC 3339 timestamp.
    #[facet(args::named)]
    pub since: Option<String>,
    /// Search the local catalog without making requests, even in a terminal.
    #[facet(args::named, default)]
    pub offline: bool,
}

impl HubStarsListArgs {
    /// # Errors
    /// Rejects invalid logins and cutoff values.
    pub fn action(self) -> eyre::Result<StarAction> {
        Ok(StarAction::List {
            query: StarQuery::new(self.user.as_deref(), self.since.as_deref())?,
            offline: self.offline,
        })
    }
}
