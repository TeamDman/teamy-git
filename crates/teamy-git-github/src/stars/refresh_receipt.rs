use super::HOST;
use super::MAX_PAGES;
use super::PAGE_SIZE;
use super::RefreshStatus;
use super::StarTime;
use super::StarUser;
use facet::Facet;

/// The observed range describes this attempt. The frontier is published
/// together with the records only on a successful commit.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
#[facet(deny_unknown_fields)]
pub struct RefreshReceipt {
    pub host: String,
    pub user: StarUser,
    pub status: RefreshStatus,
    pub started_at: StarTime,
    pub finished_at: StarTime,
    pub since: Option<StarTime>,
    pub pages: u32,
    /// HTTP requests actually attempted during this invocation.
    pub requests: u32,
    /// Total requests needed in this invocation once the page count is known.
    #[facet(default)]
    pub required_requests: Option<u32>,
    /// Logical pages whose identity came from an earlier forward pass.
    #[facet(default)]
    pub resumed_pages: u32,
    /// A complete forward pass was saved separately for a bounded retry.
    #[facet(default)]
    pub resume_until: Option<StarTime>,
    pub rechecked_pages: u32,
    pub duplicates: usize,
    pub observed: usize,
    pub stored: usize,
    pub removed: usize,
    pub newest_starred_at: Option<StarTime>,
    pub last_complete_at: Option<StarTime>,
    pub http_status: Option<u16>,
    #[facet(default)]
    pub rate_limit: Option<u64>,
    /// Most recent value reported in this attempt. Later responses may omit it.
    pub rate_remaining: Option<u64>,
    pub rate_reset_unix: Option<u64>,
    pub retry_after_seconds: Option<u64>,
    pub error: Option<String>,
}

impl RefreshReceipt {
    pub(super) fn consistent_coverage(&self) -> bool {
        let complete = self.status == RefreshStatus::Complete;
        let rechecks = if self.pages > 1 { self.pages } else { 0 };
        self.status.committed()
            && self.error.is_none()
            && self.since.is_none() == complete
            && (1..=MAX_PAGES).contains(&self.pages)
            && self.rechecked_pages == rechecks
            && self.resume_until.is_none()
            && (self.resumed_pages == 0
                || (complete
                    && self.pages > 1
                    && self.resumed_pages == self.pages
                    && self.required_requests == Some(self.pages)
                    && self.http_status == Some(200)))
            && self.requests == self.pages + rechecks - self.resumed_pages
            && self.required_requests.is_none_or(|n| n == self.requests)
            && (self.http_status == Some(200) || (rechecks > 0 && self.http_status == Some(304)))
            && self.observed <= self.stored
            && self
                .observed
                .checked_add(self.duplicates)
                .is_some_and(|rows| rows <= self.pages as usize * PAGE_SIZE)
            && if complete {
                // Version 1 allowed ambiguous empty commits and conditional
                // rechecks. New full scans require fresh, visible membership.
                (self.required_requests.is_none()
                    || (self.observed > 0 && self.http_status == Some(200)))
                    && self.observed == self.stored
                    && self.last_complete_at == Some(self.finished_at)
            } else {
                self.removed == 0
            }
    }

    pub(super) fn begin(user: StarUser, since: Option<StarTime>) -> Self {
        let now = StarTime::now();
        Self {
            host: HOST.to_owned(),
            user,
            status: RefreshStatus::Failed,
            started_at: now,
            finished_at: now,
            since,
            pages: 0,
            requests: 0,
            required_requests: None,
            resumed_pages: 0,
            resume_until: None,
            rechecked_pages: 0,
            duplicates: 0,
            observed: 0,
            stored: 0,
            removed: 0,
            newest_starred_at: None,
            last_complete_at: None,
            http_status: None,
            rate_limit: None,
            rate_remaining: None,
            rate_reset_unix: None,
            retry_after_seconds: None,
            error: None,
        }
    }
}
