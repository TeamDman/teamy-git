use crate::cli::output::CliOutput;
use crate::paths::AppHome;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_git_github::stars::StarQuery;
use teamy_git_github::stars::StarStore;

/// Read a saved catalog offline. JSON includes records and refresh coverage.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HubStarsListArgs {
    /// Saved public login. Defaults to the last successfully refreshed user.
    #[facet(args::named)]
    pub user: Option<String>,
    /// Inclusive star time, as a duration such as 7d or an RFC 3339 timestamp.
    #[facet(args::named)]
    pub since: Option<String>,
}

impl HubStarsListArgs {
    /// # Errors
    /// Returns validation and local catalog errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let query = StarQuery::new(self.user.as_deref(), self.since.as_deref())?;
        let store = StarStore::new(&AppHome::resolve()?);
        Ok(CliOutput::stars(store.list(&query)?))
    }
}
