use super::ReviewBatchReport;
use super::ReviewBatchRequest;
use super::ReviewFoldersOperation;
use super::ReviewFoldersRequest;
use super::batch_item::BatchItem;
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
    #[tracing::instrument(name = "stage_folder_batch", level = "info", skip_all)]
    pub fn execute(
        store: &SessionStore,
        request: &ReviewBatchRequest,
        cancel: &CancellationScope,
        mut progress: impl FnMut(usize, usize, Option<&str>),
    ) -> eyre::Result<ReviewBatchReport> {
        cancel.bail_if_cancelled()?;
        let keys = request.keys()?;
        let base = ReviewFoldersOperation::directory(&request.base)?;
        let head = ReviewFoldersOperation::directory(&request.head)?;
        ReviewFoldersOperation::snapshot_root(store, &base, &head)?;
        let total = keys.len();
        let mut staged = Vec::with_capacity(total);
        for (index, key) in keys.into_iter().enumerate() {
            progress(index, total, Some(&key));
            cancel.bail_if_cancelled()?;
            // A previous scan may have taken seconds. Recheck that the next
            // name still exists on both sides and has not turned into a link.
            let pair = ReviewFoldersRequest {
                base: base.clone(),
                head: head.clone(),
                session_id: None,
                view_id: None,
            }
            .select_pair(Some(&key))?;
            let item = ReviewFoldersOperation::prepare(store, pair, cancel)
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
