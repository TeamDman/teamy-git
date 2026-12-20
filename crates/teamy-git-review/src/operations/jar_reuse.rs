use super::batch_item::BatchItem;
use super::prepared_review::PreparedReview;
use super::review_jars_operation::JarInputs;
use crate::domain::SessionId;
use crate::store::SessionStore;
use eyre::Result;
use std::collections::BTreeMap;
use std::path::Path;
use teamy_cancellation::CancellationScope;
use teamy_git_jar::hash_archive;

/// A prefix is just a hint. The full archive bytes, paths and pinned comparison
/// all have to agree before reusing a snapshot. A miss takes the ordinary
/// staging path, including its collision and corrupt-session checks.
#[derive(Debug, Default)]
pub(super) struct JarReuse {
    candidates: BTreeMap<String, Vec<SessionId>>,
}

impl JarReuse {
    pub fn find(store: &SessionStore) -> Self {
        let mut result = Self::default();
        // An inability to enumerate unrelated sessions need not block the
        // batch. The save step still refuses to overwrite an existing ID.
        if let Ok(ids) = store.list_session_ids() {
            for id in ids {
                let Some((prefix, hash)) = id.as_str().rsplit_once('-') else {
                    continue;
                };
                if prefix.starts_with("batch-") && hash.len() == 40 {
                    result
                        .candidates
                        .entry(format!("{prefix}-"))
                        .or_default()
                        .push(id);
                }
            }
        }
        result
    }

    #[tracing::instrument(name = "reuse_jar_snapshot", level = "info", skip_all)]
    pub fn try_open(
        &self,
        store: &SessionStore,
        key: &str,
        inputs: &JarInputs,
        cancel: &CancellationScope,
    ) -> Result<Option<BatchItem>> {
        let Some(ids) = self.candidates.get(&BatchItem::prefix(key)) else {
            return Ok(None);
        };
        let mut hashes = None;
        for id in ids {
            cancel.bail_if_cancelled()?;
            let Ok(saved) = store.load_session(id) else {
                continue;
            };
            let Some(pair) = &saved.source.jars else {
                continue;
            };
            let left = &pair.inventory.base;
            let right = &pair.inventory.head;
            if pair.target.as_deref() != Some(key)
                || Path::new(&pair.base) != inputs.request.base
                || Path::new(&pair.head) != inputs.request.head
                || left.bytes != inputs.before.len()
                || right.bytes != inputs.after.len()
                || saved.comparison.base != saved.comparison.merge_base
            {
                continue;
            }
            let identity =
                PreparedReview::jar_identity(pair, &saved.comparison.base, &saved.comparison.head);
            if BatchItem::id(key, &identity)? != *id {
                continue;
            }
            if hashes.is_none() {
                hashes = Some((
                    hash_archive(&inputs.before, cancel)?,
                    hash_archive(&inputs.after, cancel)?,
                ));
            }
            let Some((a, b)) = hashes.as_ref() else {
                continue;
            };
            if a == &left.sha256 && b == &right.sha256 {
                return BatchItem::reopen(store, saved).map(Some);
            }
        }
        Ok(None)
    }
}
