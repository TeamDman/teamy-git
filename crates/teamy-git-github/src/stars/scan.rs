use super::RefreshReceipt;
use super::RefreshStatus;
use super::StarRecord;
use super::StarTime;
use super::artifact::Artifact;
use super::staged_scan::PageBoundaries;
use super::staged_scan::StagedScan;
use super::transport::Page;
use super::transport::Transport;
use eyre::bail;
use eyre::ensure;
use eyre::eyre;
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use teamy_cancellation::CancellationScope;

pub(super) enum Scan {
    Verified(BTreeMap<u64, StarRecord>),
    NeedsQuota(StagedScan),
}

/// Do not mix an interrupted verification pass with a later one. A complete
/// forward pass can be carried across a quota reset by its membership alone.
pub(super) async fn scan(
    mut source: Transport,
    receipt: &mut RefreshReceipt,
    page_limit: u32,
    cancel: &CancellationScope,
    baseline: Option<StarTime>,
    checkpoint: Option<StagedScan>,
) -> eyre::Result<Scan> {
    let pages = if let Some(stage) = checkpoint {
        let count = stage.validate(&receipt.user, baseline, page_limit, StarTime::now())?;
        receipt.pages = count;
        receipt.resumed_pages = count;
        receipt.required_requests = Some(count);
        source.bind_account(stage.account_id());
        source.resume_count(stage.star_count());
        match resume(&mut source, receipt, &stage).await {
            Err(_) if receipt.status == RefreshStatus::RateLimited => {
                receipt.resume_until = Some(stage.deadline());
                bail!(
                    "GitHub quota interrupted verification after {} of {count} pages. Catalog unchanged. Check retry_after_seconds and rate_reset_unix. Retry --resume with all {count} requests available before {}",
                    receipt.rechecked_pages,
                    stage.deadline()
                );
            }
            result => result?,
        }
    } else {
        let mut pages = forward(&mut source, receipt, page_limit).await?;
        let n = receipt.pages;
        receipt.required_requests = Some(if n > 1 { 2 * n } else { n });
        if n > 1
            && let Err(error) = recheck(&mut source, receipt, &mut pages).await
        {
            if receipt.status != RefreshStatus::RateLimited
                || receipt.since.is_some()
                || receipt.rate_limit.is_some_and(|limit| limit < u64::from(n))
            {
                return Err(error);
            }
            // A saved retry always covers all pages, even if some were
            // verified before another process consumed the available quota.
            let checkpoint = StagedScan::new(receipt, source.account_id(), baseline, &pages);
            source
                .observer
                .preview(pages.into_iter().flat_map(|page| page.value.rows));
            return Ok(Scan::NeedsQuota(checkpoint));
        }
        pages
    };
    merge(pages, receipt, cancel).map(Scan::Verified)
}

async fn forward(
    source: &mut Transport,
    receipt: &mut RefreshReceipt,
    limit: u32,
) -> eyre::Result<Vec<Artifact<Page>>> {
    let mut pages = Vec::new();
    let mut oldest = None;
    let mut boundaries = PageBoundaries::default();
    loop {
        ensure!(
            receipt.pages < limit,
            "Star page limit reached before the requested coverage"
        );
        let index = receipt.pages + 1;
        let artifact = source
            .fetch(index, None, receipt)
            .await?
            .ok_or_else(|| eyre!("Missing first observation of a GitHub page"))?;
        receipt.pages = index;
        for row in &artifact.value.rows {
            if receipt.since.is_none() {
                boundaries.observe(row.id, pages.len())?;
            }
            ensure!(
                oldest.is_none_or(|previous| row.starred_at <= previous),
                "GitHub stars are not in descending time order"
            );
            oldest = Some(row.starred_at);
        }
        // Equal timestamps can span several pages.
        let done = !artifact.value.next
            || receipt
                .since
                .zip(oldest)
                .is_some_and(|(since, last)| last < since);
        source.received(&artifact.value, receipt);
        pages.push(artifact);
        if done {
            return Ok(pages);
        }
    }
}

async fn recheck(
    source: &mut Transport,
    receipt: &mut RefreshReceipt,
    pages: &mut [Artifact<Page>],
) -> eyre::Result<()> {
    for (index, original) in (1..=receipt.pages).rev().zip(pages.iter_mut().rev()) {
        source.check_budget(receipt, index)?;
        // Never infer a terminal page or authorize removals from a 304:
        // even a current validator may omit pagination links. Only a
        // non-terminal, merge-only page may reuse this scan's response.
        let cached = (receipt.since.is_some() && original.value.next).then_some(&*original);
        if let Some(again) = source.fetch(index, cached, receipt).await? {
            ensure!(
                again.value.same_membership(&original.value),
                "GitHub stars changed during pagination. Retry the refresh"
            );
            *original = again;
        }
        receipt.rechecked_pages += 1;
        source.verified(receipt);
    }
    Ok(())
}

async fn resume(
    source: &mut Transport,
    receipt: &mut RefreshReceipt,
    stage: &StagedScan,
) -> eyre::Result<Vec<Artifact<Page>>> {
    let mut pages = Vec::new();
    for index in (1..=receipt.pages).rev() {
        // The first fresh response reports this window's budget. No ETag or
        // repository metadata is taken from a previous invocation.
        ensure!(
            StarTime::now() <= stage.deadline(),
            "Checkpoint expired during verification. Start a new full refresh"
        );
        source.check_budget(receipt, index)?;
        let fresh = source
            .fetch(index, None, receipt)
            .await?
            .ok_or_else(|| eyre!("Missing fresh page during resume"))?;
        ensure!(
            stage.matches(index, &fresh.value),
            "GitHub stars changed since the forward scan on page {index}. Start a new full refresh without --resume"
        );
        receipt.rechecked_pages += 1;
        source.verified(receipt);
        pages.push(fresh);
    }
    ensure!(
        StarTime::now() <= stage.deadline(),
        "Checkpoint expired during verification. Start a new full refresh"
    );
    pages.reverse();
    Ok(pages)
}

fn merge(
    pages: Vec<Artifact<Page>>,
    receipt: &mut RefreshReceipt,
    cancel: &CancellationScope,
) -> eyre::Result<BTreeMap<u64, StarRecord>> {
    let mut records = BTreeMap::new();
    for artifact in pages {
        ensure!(!cancel.is_cancelled(), "Refresh cancelled");
        for row in artifact.value.rows {
            if receipt.since.is_some_and(|since| row.starred_at < since) {
                continue;
            }
            match records.entry(row.id) {
                Entry::Vacant(entry) => {
                    entry.insert(row);
                }
                Entry::Occupied(mut entry) => {
                    receipt.duplicates += 1;
                    let old = entry.get();
                    if (row.starred_at, row.observed_at) >= (old.starred_at, old.observed_at) {
                        entry.insert(row);
                    }
                }
            }
        }
    }
    receipt.observed = records.len();
    Ok(records)
}
