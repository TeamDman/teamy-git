//! A terminal can keep a reader alive across quota resets. Scripted refreshes
//! still return after one attempt. The writer lease is never held while waiting.
use super::MAX_PAGES;
use super::QuotaWait;
use super::RefreshReceipt;
use super::RefreshStatus;
use super::StarEvent;
use super::StarQuery;
use super::StarStore;
use super::StarTime;
use eyre::ensure;
use std::time::Duration;
use teamy_cancellation::CancellationScope;

// An exhausted account can need a reset before its forward pass AND a
// reset before verification. Leave room for reset rounding and a secondary
// Retry-After. The independent two-hour checkpoint deadline always wins.
const MAX_WAITS: u32 = 5;
const MAX_WAIT_SECONDS: u64 = 3 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshMode {
    /// Full reconciliation or an explicit --since merge.
    Refresh,
    /// Require the user's existing checkpoint.
    Resume,
    /// Continue a suspended full scan or fetch only stars at or after the
    /// newest saved star. A list filter is independent of refresh coverage.
    Update,
}

impl StarStore {
    /// Refresh a pinned account, automatically waiting for bounded quota
    /// resets and resuming complete forward passes. Each attempt uses the
    /// same verification, receipts and atomic publication as scripted reads.
    /// # Errors
    /// Propagates validation, cancellation and local storage errors.
    pub async fn refresh_interactive(
        &self,
        query: &StarQuery,
        max_pages: Option<u32>,
        mode: RefreshMode,
        cancel: &CancellationScope,
    ) -> eyre::Result<RefreshReceipt> {
        cancel.bail_if_cancelled()?;
        let limit = max_pages.unwrap_or(MAX_PAGES);
        ensure!(
            (1..=MAX_PAGES).contains(&limit),
            "--max-pages must be between 1 and {MAX_PAGES}"
        );
        let mut pinned = self.bind(query)?;
        let mut resume = mode == RefreshMode::Resume;
        ensure!(
            !resume || pinned.since.is_none(),
            "--resume cannot be combined with --since"
        );
        let mut pending = None;
        let mut fallback_since = None;
        if mode == RefreshMode::Update {
            let catalog = self.load()?;
            let previous = catalog.begin(&pinned)?;
            fallback_since = previous.newest_starred_at;
            pinned.since = fallback_since;
            if let Some(previous_pass) =
                self.pending(&previous.user, catalog.last_update(&previous.user), limit)?
            {
                resume = true;
                pinned.since = None;
                self.observer
                    .send(StarEvent::Progress(previous_pass.progress));
                pending = previous_pass.quota;
            }
        }
        let mut waited = 0;
        let mut waits = 0;
        let mut requests = 0;
        loop {
            cancel.bail_if_cancelled()?;
            let prior = pending.take();
            let restored = prior.is_some();
            let receipt = if let Some(last) = prior {
                last
            } else if resume {
                self.resume(&pinned, max_pages, cancel).await?
            } else {
                self.refresh(&pinned, max_pages, cancel).await?
            };
            if !restored {
                requests += receipt.requests;
            }
            let Some(seconds) = retry_delay(&receipt, waits, StarTime::now(), waited, restored)
            else {
                // An old quota forecast may have become impossible to use.
                // It is never the result of this invocation.
                if restored {
                    resume = false;
                    pinned.since = fallback_since;
                    continue;
                }
                return Ok(receipt);
            };
            resume |= receipt.resume_until.is_some();
            if seconds == 0 {
                continue;
            }
            waits += 1;
            waited += seconds;
            let wait = QuotaWait::new(
                Duration::from_secs(seconds),
                receipt.resume_until,
                receipt.pages,
                requests,
                receipt.rate_remaining,
            );
            self.observer.send(StarEvent::Waiting(wait));
            wait.wait(cancel).await?;
        }
    }
}

// Prefer Retry-After for secondary limits. An exhausted primary quota also
// needs its advertised reset. Never busy-loop on a stale or absent header.
pub(super) fn retry_delay(
    receipt: &RefreshReceipt,
    attempt: u32,
    now: StarTime,
    waited: u64,
    restored: bool,
) -> Option<u64> {
    if receipt.status != RefreshStatus::RateLimited || attempt >= MAX_WAITS {
        return None;
    }
    let resume = receipt.resume_until.is_some();
    // If a complete forward pass could not be staged locally, further quota
    // cannot make that publication succeed. Preserve the one-shot diagnostic.
    if !resume
        && receipt.since.is_none()
        && receipt.pages > 1
        && receipt.required_requests.is_some()
    {
        return None;
    }
    let need = if resume {
        receipt.pages
    } else {
        receipt
            .required_requests
            .unwrap_or(receipt.pages.saturating_add(1))
    };
    if receipt
        .rate_limit
        .is_some_and(|limit| limit < u64::from(need))
    {
        return None;
    }
    let now = now.unix();
    let reset = receipt
        .rate_reset_unix
        .map(|at| at.saturating_add(1).saturating_sub(now));
    let retry = receipt.retry_after_seconds.map(|seconds| {
        let elapsed = if restored {
            now.saturating_sub(receipt.finished_at.unix())
        } else {
            0
        };
        seconds.saturating_sub(elapsed)
    });
    let primary = receipt.http_status == Some(200)
        || receipt
            .rate_remaining
            .is_some_and(|left| left < u64::from(need));
    let seconds = match (primary, reset, retry) {
        (true, Some(until), after) => until.max(after.unwrap_or(0)),
        (_, _, Some(after)) => after,
        (_, Some(until), None) => until,
        _ => 60 << attempt,
    };
    let delay = if restored {
        seconds
    } else if seconds == 0 {
        // A small client/server clock skew must not spend every retry in
        // the first few seconds after a reset that appears to have passed.
        5 << attempt
    } else {
        seconds
    };
    if delay.saturating_add(waited) > MAX_WAIT_SECONDS
        || receipt
            .resume_until
            .is_some_and(|deadline| now.saturating_add(delay) >= deadline.unix())
    {
        return None;
    }
    Some(delay)
}
