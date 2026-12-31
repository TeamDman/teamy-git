use super::HOST;
use super::MEDIA_TYPE;
use super::PAGE_SIZE;
use super::RefreshReceipt;
use super::RefreshStatus;
use super::StarEvent;
use super::StarProgress;
use super::StarRecord;
use super::StarTime;
use super::StarUser;
use super::artifact::Artifact;
use super::artifact::Identity;
use super::pagination::Pagination;
use super::progress::Observer;
use super::wire::Starred;
use crate::github_api::API_VERSION;
use crate::github_api::CONNECT_TIMEOUT;
use crate::github_api::REQUEST_TIMEOUT;
use crate::github_api::USER_AGENT;
use eyre::Context;
use eyre::bail;
use eyre::ensure;
use eyre::eyre;
use reqwest::Client;
use reqwest::Response;
use reqwest::StatusCode;
use reqwest::Url;
use reqwest::header::ACCEPT;
use reqwest::header::ETAG;
use reqwest::header::HeaderMap;
use reqwest::header::IF_NONE_MATCH;
use reqwest::header::LINK;
use reqwest::redirect::Policy;
use reqwest::retry::never;

const PAGE_BYTES: usize = 4 * 1024 * 1024;
const SCAN_BYTES: usize = 128 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Page {
    pub rows: Vec<StarRecord>,
    pub next: bool,
}

impl Page {
    // Repository metadata can legitimately change without moving any star.
    // Both representations have already passed identity and visibility checks.
    pub fn same_membership(&self, other: &Self) -> bool {
        let key = |row: &StarRecord| (row.id, row.starred_at);
        self.next == other.next && self.rows.iter().map(key).eq(other.rows.iter().map(key))
    }
}

#[derive(Debug)]
pub(super) struct Transport {
    client: Client,
    endpoint: Url,
    pagination: Pagination,
    pub(super) observer: Observer,
    progress: StarProgress,
    remaining: usize,
    // Last reported remaining quota, less later attempts with no header.
    // The receipt keeps the actual reported value separate from this bound.
    request_budget: Option<u64>,
}

fn header(headers: &HeaderMap, name: &str) -> Option<u64> {
    headers.get(name)?.to_str().ok()?.parse().ok()
}

impl Transport {
    pub fn new(
        user: &StarUser,
        observer: Observer,
        #[cfg(test)] fixture: Option<&Url>,
    ) -> eyre::Result<Self> {
        let origin = format!("https://{HOST}");
        #[cfg(test)]
        let origin = fixture.map_or(origin, |url| url.origin().ascii_serialization());
        let endpoint = Url::parse(&format!("{origin}/users/{user}/starred"))?;
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .redirect(Policy::none())
            .no_proxy()
            .retry(never())
            .build()
            .wrap_err("Could not initialize the public GitHub client")?;
        Ok(Self {
            client,
            endpoint,
            remaining: SCAN_BYTES,
            request_budget: None,
            pagination: Pagination::default(),
            observer,
            progress: StarProgress::default(),
        })
    }

    pub fn received(&mut self, page: &Page, receipt: &RefreshReceipt) {
        // A Link last-page target describes the entire account. During an
        // incremental update we only need the prefix through the cutoff.
        if receipt.since.is_none() {
            self.progress.pages = self.pagination.last_page;
        }
        self.progress.stars += page.rows.len();
        if !page.next {
            self.progress.total = Some(self.progress.stars);
        }
        self.progress.remaining = receipt.rate_remaining;
        self.observer.send(StarEvent::Progress(self.progress));
    }

    pub fn resume_count(&mut self, stars: usize) {
        self.progress.stars = stars;
        self.progress.total = Some(stars);
    }

    pub fn verified(&mut self, receipt: &RefreshReceipt) {
        self.progress.verified = receipt.rechecked_pages;
        self.progress.remaining = receipt.rate_remaining;
        self.observer.send(StarEvent::Progress(self.progress));
    }

    pub fn account_id(&self) -> Option<u64> {
        self.pagination.user_id
    }

    pub fn bind_account(&mut self, account_id: Option<u64>) {
        self.pagination.user_id = account_id;
    }

    fn identity(&self, page: u32) -> Identity {
        let mut url = self.endpoint.clone();
        url.set_query(Some(&format!(
            "sort=created&direction=desc&per_page={PAGE_SIZE}&page={page}"
        )));
        Identity {
            url: url.into(),
            media_type: MEDIA_TYPE,
            auth_partition: "public-anonymous",
        }
    }

    fn record_quota(&mut self, headers: &HeaderMap, receipt: &mut RefreshReceipt) -> Option<u64> {
        receipt.rate_limit = header(headers, "x-ratelimit-limit").or(receipt.rate_limit);
        let remaining = header(headers, "x-ratelimit-remaining");
        self.request_budget =
            remaining.or_else(|| self.request_budget.map(|n| n.saturating_sub(1)));
        receipt.rate_remaining = remaining.or(receipt.rate_remaining);
        receipt.rate_reset_unix = header(headers, "x-ratelimit-reset").or(receipt.rate_reset_unix);
        receipt.retry_after_seconds = header(headers, "retry-after");
        remaining
    }

    pub fn check_budget(&self, receipt: &mut RefreshReceipt, needed: u32) -> eyre::Result<()> {
        if let Some(left) = self.request_budget
            && left < u64::from(needed)
        {
            receipt.status = RefreshStatus::RateLimited;
            bail!(
                "Verification needs {needed} more requests and the last known budget allows {left}. Check rate_reset_unix before retrying or choose a shorter --since range"
            );
        }
        Ok(())
    }

    fn begin_request(&mut self, page: u32, receipt: &mut RefreshReceipt) -> eyre::Result<()> {
        // Do not spend another request when a successful page exhausted the
        // anonymous budget. The final required response may still commit.
        if self.request_budget == Some(0) {
            receipt.status = RefreshStatus::RateLimited;
            bail!(
                "GitHub quota exhausted after {} requests ({} forward pages and {} rechecks). No catalog changes. Check rate_reset_unix or use a shorter --since range",
                receipt.requests,
                receipt.pages - receipt.resumed_pages,
                receipt.rechecked_pages
            );
        }
        receipt.requests += 1;
        receipt.http_status = None;
        self.progress.request(page, receipt);
        self.observer.send(StarEvent::Progress(self.progress));
        Ok(())
    }

    /// A 304 is meaningful only for a validated page from this very scan.
    pub async fn fetch(
        &mut self,
        page: u32,
        prior: Option<&Artifact<Page>>,
        receipt: &mut RefreshReceipt,
    ) -> eyre::Result<Option<Artifact<Page>>> {
        let identity = self.identity(page);
        let mut request = self
            .client
            .get(&identity.url)
            .header(ACCEPT, identity.media_type)
            .header("X-GitHub-Api-Version", API_VERSION);
        let validator = prior.and_then(|entry| entry.validator(&identity));
        if let Some(tag) = validator {
            request = request.header(IF_NONE_MATCH, tag);
        }
        self.begin_request(page, receipt)?;
        let response = request.send().await.map_err(|e| {
            let context = if e.is_timeout() {
                "GitHub request timed out"
            } else if e.is_connect() {
                "Could not connect to GitHub"
            } else {
                "GitHub request failed"
            };
            eyre!("{context} ({:#})", eyre::Report::new(e.without_url()))
        })?;
        let status = response.status();
        let headers = response.headers();
        receipt.http_status = Some(status.as_u16());
        let reported_remaining = self.record_quota(headers, receipt);
        match status {
            StatusCode::NOT_MODIFIED => {
                ensure!(validator.is_some(), "Unsolicited GitHub 304");
                if headers.contains_key(LINK) {
                    let next = self.pagination.has_next(headers, &self.endpoint, page)?;
                    ensure!(
                        prior.is_some_and(|a| a.value.next == next),
                        "Star pagination changed during recheck"
                    );
                }
                return Ok(None);
            }
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
                if status == StatusCode::TOO_MANY_REQUESTS
                    || reported_remaining == Some(0)
                    || receipt.retry_after_seconds.is_some()
                {
                    receipt.status = RefreshStatus::RateLimited;
                    bail!(
                        "GitHub rate limit reached. Check retry_after_seconds and rate_reset_unix before retrying"
                    );
                }
                bail!(
                    "GitHub denied public access (403). The anonymous client may be rate limited"
                );
            }
            StatusCode::NOT_FOUND => {
                bail!("Public GitHub account not found");
            }
            StatusCode::OK => {}
            status if status.is_redirection() => {
                bail!("Refusing a redirected GitHub stars request");
            }
            status => {
                bail!("GitHub returned HTTP {}", status.as_u16());
            }
        }
        let next = self.pagination.has_next(headers, &self.endpoint, page)?;
        let etag = headers
            .get(ETAG)
            .and_then(|v| v.to_str().ok())
            .filter(|s| {
                s.len() <= 512 && s.ends_with('"') && (s.starts_with('"') || s.starts_with("W/\""))
            })
            .map(str::to_owned);
        let has_links = headers.contains_key(LINK);
        let rows = self.read_page(response).await?;
        if rows.is_empty() {
            ensure!(
                !next && (page == 1 || !has_links),
                "Empty page inside star pagination. Start a new full refresh"
            );
            // A private profile and a genuinely empty list look identical here.
            // Filtering a nonempty response down to zero is handled separately.
            receipt.status = RefreshStatus::VisibilityUnknown;
            bail!(
                "GitHub returned an empty anonymous list on page {page} (HTTP 200). A private profile can hide all stars, or the page may have moved. Check public visibility. The catalog and its last complete time are unchanged"
            );
        }
        Ok(Some(Artifact {
            identity,
            etag,
            value: Page { rows, next },
        }))
    }

    async fn read_page(&mut self, mut response: Response) -> eyre::Result<Vec<StarRecord>> {
        let limit = PAGE_BYTES.min(self.remaining);
        ensure!(
            response
                .content_length()
                .is_none_or(|len| len <= limit as u64),
            "GitHub star response exceeds the byte budget"
        );
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .wrap_err("Incomplete GitHub star response")?
        {
            ensure!(
                chunk.len() <= limit - bytes.len(),
                "GitHub star response exceeds the byte budget"
            );
            bytes.extend_from_slice(&chunk);
        }
        self.remaining -= bytes.len();
        // The parser may quote the response body. Keep it out of failure receipts.
        let rows: Vec<Starred> = facet_json::from_slice(&bytes)
            .map_err(|_invalid_body| eyre!("Malformed timestamped GitHub star response"))?;
        ensure!(
            rows.len() <= PAGE_SIZE,
            "GitHub returned too many stars on one page"
        );
        let observed_at = StarTime::now();
        rows.into_iter()
            .map(|item| item.into_record(observed_at))
            .collect()
    }
}
