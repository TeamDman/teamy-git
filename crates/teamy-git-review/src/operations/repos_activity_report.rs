use super::RepoActivityDiscoverySource;
use super::RepoActivityEntry;
use chrono::DateTime;
use chrono::Utc;
use facet::Facet;

/// Structured report emitted by `teamy-git repos activity` and consumed by the desktop GUI.
#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct ReposActivityReport {
    /// UTC timestamp when the report was generated.
    pub generated_at: DateTime<Utc>,
    /// Discovery backend used to locate checkouts.
    pub discovery_source: RepoActivityDiscoverySource,
    /// Human-readable lookback window (such as `48h`), or `None` when `--all` was requested.
    pub since: Option<String>,
    /// Inclusive UTC activity cutoff timestamp when a window was applied.
    pub cutoff_at: Option<DateTime<Utc>>,
    /// Whether results were filtered to dirty working trees only.
    pub dirty_only: bool,
    /// Whether results were filtered to ahead-of-upstream or missing-upstream repositories only.
    pub unpushed_only: bool,
    /// Total deduplicated checkout roots discovered before inspection.
    pub discovered_count: usize,
    /// Number of discovered checkouts successfully inspected.
    pub inspected_count: usize,
    /// Number of discovered checkouts skipped because they were bare, stale, or unreadable.
    pub skipped_count: usize,
    /// Total matching repositories before applying any `--limit` truncation.
    pub total_matching: usize,
    /// Matching repositories sorted by `last_activity_at` descending (newest activity first).
    pub repositories: Vec<RepoActivityEntry>,
}
