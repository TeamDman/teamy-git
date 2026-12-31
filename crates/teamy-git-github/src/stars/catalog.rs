use super::HOST;
use super::RefreshReceipt;
use super::RefreshStatus;
use super::StarList;
use super::StarQuery;
use super::StarRecord;
use super::StarTime;
use super::StarUser;
use eyre::ensure;
use eyre::eyre;
use facet::Facet;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

const VERSION: u32 = 2;
pub(super) const NO_ACCOUNT: &str =
    "No saved star account. Run teamy-git hub user set USERNAME or pass --user USERNAME";

/// One commit point covers account selection, all records and their receipts.
#[derive(Debug, Facet)]
#[facet(deny_unknown_fields)]
pub(super) struct Catalog {
    schema_version: u32,
    host: String,
    default_user: Option<StarUser>,
    accounts: Vec<StarList>,
}

impl Default for Catalog {
    fn default() -> Self {
        Self {
            schema_version: VERSION,
            host: HOST.to_owned(),
            default_user: None,
            accounts: Vec::new(),
        }
    }
}

impl Catalog {
    pub fn validate(&self) -> eyre::Result<()> {
        ensure!(
            matches!(self.schema_version, 1 | VERSION) && self.host == HOST,
            "Unsupported stars catalog schema or host"
        );
        let mut users = BTreeSet::new();
        for list in &self.accounts {
            let receipt = &list.refresh;
            ensure!(
                StarUser::parse(receipt.user.as_str())? == receipt.user
                    && users.insert(&receipt.user),
                "Invalid or duplicate stars account"
            );
            ensure!(
                receipt.host == HOST
                    && receipt.consistent_coverage()
                    && receipt.stored == list.records.len()
                    && list.filtered_since.is_none()
                    && receipt.newest_starred_at == list.records.first().map(|row| row.starred_at),
                "Inconsistent catalog receipt"
            );
            let mut ids = BTreeSet::new();
            for row in &list.records {
                row.validate()?;
                ensure!(ids.insert(row.id), "Duplicate stored star id");
            }
            ensure!(
                list.records.is_sorted_by_key(StarRecord::sort_key),
                "Unsorted star records"
            );
        }
        ensure!(
            self.default_user
                .as_ref()
                .map_or(users.is_empty(), |u| users.contains(u)),
            "Invalid default GitHub stars account"
        );
        Ok(())
    }

    pub fn default_user(&self) -> Option<StarUser> {
        self.default_user.clone()
    }

    pub fn select(&self, query: &StarQuery) -> eyre::Result<StarUser> {
        query
            .user
            .as_ref()
            .or(self.default_user.as_ref())
            .cloned()
            .ok_or_else(|| eyre!(NO_ACCOUNT))
    }

    pub fn snapshot(self, query: &StarQuery) -> eyre::Result<Option<StarList>> {
        let user = self.select(query)?;
        let Some(mut list) = self.accounts.into_iter().find(|a| a.refresh.user == user) else {
            return Ok(None);
        };
        if let Some(since) = query.since {
            list.records.retain(|row| row.starred_at >= since);
            list.filtered_since = Some(since);
        }
        Ok(Some(list))
    }

    pub fn last_update(&self, user: &StarUser) -> Option<StarTime> {
        self.accounts
            .iter()
            .find(|a| &a.refresh.user == user)
            .map(|a| a.refresh.finished_at)
    }

    pub fn begin(&self, query: &StarQuery) -> eyre::Result<RefreshReceipt> {
        let user = self.select(query)?;
        let mut receipt = RefreshReceipt::begin(user, query.since);
        if let Some(prior) = self
            .accounts
            .iter()
            .find(|a| a.refresh.user == receipt.user)
        {
            receipt.stored = prior.records.len();
            receipt.newest_starred_at = prior.refresh.newest_starred_at;
            receipt.last_complete_at = prior.refresh.last_complete_at;
        }
        Ok(receipt)
    }

    pub fn reconcile(
        &mut self,
        mut receipt: RefreshReceipt,
        mut rows: BTreeMap<u64, StarRecord>,
    ) -> RefreshReceipt {
        // Only a successful publication migrates the prior receipt schema.
        self.schema_version = VERSION;
        let partial = receipt.since.is_some();
        receipt.finished_at = StarTime::now();
        if let Some(pos) = self
            .accounts
            .iter()
            .position(|a| a.refresh.user == receipt.user)
        {
            for old in self.accounts.remove(pos).records {
                if partial {
                    rows.entry(old.id).or_insert(old);
                } else if !rows.contains_key(&old.id) {
                    receipt.removed += 1;
                }
            }
        }
        if partial {
            receipt.status = RefreshStatus::Partial;
        } else {
            receipt.status = RefreshStatus::Complete;
            receipt.last_complete_at = Some(receipt.finished_at);
        }
        let mut records: Vec<_> = rows.into_values().collect();
        records.sort_unstable_by_key(StarRecord::sort_key);
        receipt.newest_starred_at = records.first().map(|row| row.starred_at);
        receipt.stored = records.len();
        self.default_user = Some(receipt.user.clone());
        self.accounts.push(StarList {
            refresh: receipt.clone(),
            filtered_since: None,
            records,
        });
        receipt
    }
}
