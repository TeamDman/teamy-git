//! A short-lived witness for a complete public forward pass. Only page
//! membership is kept. A resume must obtain every repository anew.
use super::HOST;
use super::MAX_PAGES;
use super::PAGE_SIZE;
use super::RefreshReceipt;
use super::StarTime;
use super::StarUser;
use super::artifact::Artifact;
use super::transport::Page;
use eyre::ensure;
use facet::Facet;
use std::collections::BTreeMap;

/// GitHub can move the last repository on one page to the head of the
/// next when a star is added mid-scan. Such a pass cannot prove removals.
#[derive(Default)]
pub(super) struct PageBoundaries(BTreeMap<u64, usize>);

impl PageBoundaries {
    pub fn observe(&mut self, id: u64, page: usize) -> eyre::Result<()> {
        ensure!(
            *self.0.entry(id).or_insert(page) == page,
            "A GitHub star crossed a page boundary. Start a new full refresh without --resume"
        );
        Ok(())
    }
}

const VERSION: u32 = 1;
const SCOPE: &str = "public-anonymous";

#[derive(Debug, Facet, PartialEq, Eq)]
#[facet(deny_unknown_fields)]
struct Member {
    id: u64,
    starred_at: StarTime,
}

#[derive(Debug, Facet)]
#[facet(deny_unknown_fields)]
pub(super) struct StagedScan {
    version: u32,
    host: String,
    scope: String,
    user: StarUser,
    account_id: Option<u64>,
    baseline: Option<StarTime>,
    started_at: StarTime,
    pages: Vec<Vec<Member>>,
}

impl StagedScan {
    pub fn new(
        receipt: &RefreshReceipt,
        account_id: Option<u64>,
        baseline: Option<StarTime>,
        pages: &[Artifact<Page>],
    ) -> Self {
        Self {
            version: VERSION,
            host: HOST.to_owned(),
            scope: SCOPE.to_owned(),
            user: receipt.user.clone(),
            account_id,
            baseline,
            started_at: receipt.started_at,
            pages: pages
                .iter()
                .map(|p| {
                    p.value
                        .rows
                        .iter()
                        .map(|row| Member {
                            id: row.id,
                            starred_at: row.starred_at,
                        })
                        .collect()
                })
                .collect(),
        }
    }

    pub fn started_at(&self) -> StarTime {
        self.started_at
    }

    pub fn star_count(&self) -> usize {
        self.pages.iter().map(Vec::len).sum()
    }

    pub fn deadline(&self) -> StarTime {
        self.started_at.resume_deadline()
    }

    pub fn account_id(&self) -> Option<u64> {
        self.account_id
    }

    pub fn validate(
        &self,
        user: &StarUser,
        baseline: Option<StarTime>,
        max_pages: u32,
        now: StarTime,
    ) -> eyre::Result<u32> {
        ensure!(
            self.version == VERSION
                && self.host == HOST
                && self.scope == SCOPE
                && &self.user == user
                && self.account_id != Some(0),
            "Checkpoint scope mismatch. Start a new full refresh"
        );
        ensure!(
            self.baseline == baseline,
            "A newer refresh superseded this checkpoint. Start a new full refresh"
        );
        ensure!(
            self.started_at <= now && now <= self.deadline(),
            "Checkpoint expired or clock changed. Start a new full refresh"
        );
        let count = u32::try_from(self.pages.len())?;
        ensure!(
            (2..=MAX_PAGES).contains(&count),
            "Invalid checkpoint page count"
        );
        ensure!(
            count <= max_pages,
            "Checkpoint requires {count} pages. Increase --max-pages"
        );
        ensure!(
            self.pages
                .iter()
                .all(|rows| (1..=PAGE_SIZE).contains(&rows.len()))
                && self.pages.iter().flatten().all(|row| row.id > 0)
                && self
                    .pages
                    .iter()
                    .flatten()
                    .is_sorted_by(|a, b| a.starred_at >= b.starred_at),
            "Invalid checkpoint membership. Start a new full refresh"
        );
        let mut boundaries = PageBoundaries::default();
        for (index, rows) in self.pages.iter().enumerate() {
            for row in rows {
                boundaries.observe(row.id, index)?;
            }
        }
        Ok(count)
    }

    pub fn matches(&self, number: u32, current: &Page) -> bool {
        let index = number as usize - 1;
        let expected = &self.pages[index];
        current.next == (index + 1 < self.pages.len())
            && expected
                .iter()
                .map(|r| (r.id, r.starred_at))
                .eq(current.rows.iter().map(|r| (r.id, r.starred_at)))
    }
}
