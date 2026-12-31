//! Transient events for a single reader. Nothing here changes the catalog.
use super::QuotaWait;
use super::RefreshReceipt;
use super::StarRecord;
use std::fmt;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StarProgress {
    /// One-based page number in flight or just returned.
    pub page: u32,
    /// Last page from a validated Link header, or the actual end.
    pub pages: Option<u32>,
    pub requests: u32,
    pub stars: usize,
    /// GitHub reports the number of pages before the exact row count is known.
    pub total: Option<usize>,
    pub incremental: bool,
    pub verifying: bool,
    pub verified: u32,
    pub remaining: Option<u64>,
}

#[derive(Debug)]
pub enum StarEvent {
    Progress(StarProgress),
    /// A complete forward pass awaiting verification. Never a committed list.
    Preview(Vec<StarRecord>),
    Waiting(QuotaWait),
}

#[derive(Clone, Default)]
pub(super) struct Observer(Option<Arc<dyn Fn(StarEvent) + Send + Sync>>);

impl fmt::Debug for Observer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Observer")
            .field("active", &self.0.is_some())
            .finish()
    }
}

impl Observer {
    pub fn new(listener: impl Fn(StarEvent) + Send + Sync + 'static) -> Self {
        Self(Some(Arc::new(listener)))
    }

    pub fn send(&self, event: StarEvent) {
        if let Some(listener) = &self.0 {
            listener(event);
        }
    }

    pub fn preview(&self, records: impl Iterator<Item = StarRecord>) {
        if let Some(listener) = &self.0 {
            listener(StarEvent::Preview(records.collect()));
        }
    }
}

impl StarProgress {
    /// Upper bound from the validated pagination link. GitHub sends no
    /// exact total before the last page.
    #[must_use]
    pub fn upper_bound(self) -> Option<usize> {
        if self.incremental {
            return None;
        }
        self.pages.map(|p| p as usize * super::PAGE_SIZE)
    }

    pub(super) fn request(&mut self, page: u32, receipt: &RefreshReceipt) {
        self.page = page;
        self.incremental = receipt.since.is_some();
        self.requests = receipt.requests;
        self.verifying = receipt.required_requests.is_some();
        self.verified = receipt.rechecked_pages;
        if self.verifying {
            self.pages = Some(receipt.pages);
        }
    }
}
