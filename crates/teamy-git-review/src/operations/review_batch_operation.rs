use super::ReviewBatchReport;
use super::ReviewBatchRequest;
use super::ReviewFoldersRequest;
use super::TagMatching;
use super::batch_item::BatchItem;
use super::pair_plan::PairPlan;
use crate::store::SessionStore;
use eyre::WrapErr;
use teamy_cancellation::CancellationScope;

#[derive(Debug)]
pub struct ReviewBatchOperation;

impl ReviewBatchOperation {
    /// Stage each pair separately to keep memory bounded. Report (completed,
    /// total, next key) before scanning, and None just before publication.
    /// A cancelled scan drops all temporary packs. Publication starts only
    /// once every pair is ready and runs to completion without interruption.
    ///
    /// # Errors
    /// Rejects missing, duplicate or unsafe targets. If a store error occurs
    /// during publication, the error gives the count of completed reviews.
    /// An unchanged retry reuses those reviews.
    pub fn execute(
        store: &SessionStore,
        request: &ReviewBatchRequest,
        cancel: &CancellationScope,
        progress: impl FnMut(usize, usize, Option<&str>),
    ) -> eyre::Result<ReviewBatchReport> {
        Self::execute_with_tags(store, request, None, cancel, progress)
    }

    /// Pin all matching tags at the start of the batch. A moved branch or tag
    /// cannot substitute a different commit while earlier pairs are staged.
    ///
    /// # Errors
    /// Returns discovery and snapshot errors as for [`Self::execute`].
    #[tracing::instrument(name = "stage_folder_batch", level = "info", skip_all)]
    pub fn execute_with_tags(
        store: &SessionStore,
        request: &ReviewBatchRequest,
        tags: Option<&TagMatching>,
        cancel: &CancellationScope,
        mut progress: impl FnMut(usize, usize, Option<&str>),
    ) -> eyre::Result<ReviewBatchReport> {
        cancel.bail_if_cancelled()?;
        let plan = PairPlan::load(store, &request.base, &request.head, tags)?;
        let keys = plan
            .choices
            .batch_keys(&request.pairs, request.all_sources)?;
        let total = keys.len();
        let mut staged = Vec::with_capacity(total);
        for (index, key) in keys.into_iter().enumerate() {
            progress(index, total, Some(&key));
            cancel.bail_if_cancelled()?;
            let pair = ReviewFoldersRequest {
                base: request.base.clone(),
                head: request.head.clone(),
                session_id: None,
                view_id: None,
            };
            let item = plan
                .stage(store, &key, pair, cancel)
                .and_then(|prepared| BatchItem::stage(store, &key, prepared))
                .wrap_err_with(|| format!("Cannot prepare {key}"))?;
            staged.push((key, item));
        }
        cancel.bail_if_cancelled()?;
        progress(total, total, None);
        cancel.bail_if_cancelled()?;
        let mut reviews = Vec::with_capacity(total);
        for (pair, item) in staged {
            let review = item.finish(store, pair.clone()).wrap_err_with(|| {
                format!("Failed to save {pair} after {} of {total} reviews. Retry to reuse completed reviews.", reviews.len())
            })?;
            reviews.push(review);
        }
        Ok(ReviewBatchReport {
            file_count: reviews.iter().map(|item| item.review.file_count).sum(),
            reviews,
        })
    }
}
