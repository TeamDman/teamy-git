use crate::cli::output::CliOutput;
use crate::paths::AppHome;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use std::time::Duration;
use std::time::Instant;
use teamy_cancellation::CancellationScope;
use teamy_git_github::stars::StarQuery;
use teamy_git_github::stars::StarStore;

/// Read public GitHub stars anonymously and return a refresh receipt.
/// Full scans reconcile membership. Partial scans keep unobserved records.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HubStarsRefreshArgs {
    /// Public login. A successful refresh saves it as the default. Required the first time.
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
    /// Returns validation and storage errors. A failed receipt exits unsuccessfully.
    pub async fn invoke(self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        let query = StarQuery::new(self.user.as_deref(), self.since.as_deref())?;
        let store = StarStore::new(&AppHome::resolve()?);
        let start = Instant::now();
        let receipt = if self.resume {
            store.resume(&query, self.max_pages, cancel).await?
        } else {
            store.refresh(&query, self.max_pages, cancel).await?
        };
        let elapsed = start.elapsed();
        if elapsed > Duration::from_secs(10) {
            tracing::warn!(
                ?elapsed,
                pages = receipt.pages,
                requests = receipt.requests,
                status = receipt.status.as_str(),
                "GitHub stars refresh exceeded ten seconds"
            );
        }
        Ok(CliOutput::star_refresh(receipt))
    }
}
