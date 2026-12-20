use super::ReviewBatchReport;
use super::ReviewBatchRequest;
use super::ReviewFoldersRequest;
use super::ReviewJarsRequest;
use super::ReviewPairsOperation;
use super::TagMatching;
use super::batch_item::BatchItem;
use super::jar_reuse::JarReuse;
use super::pair_plan::PairPlan;
use super::review_jars_operation::JarInputs;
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
        progress: impl FnMut(usize, usize, Option<&str>),
    ) -> eyre::Result<ReviewBatchReport> {
        cancel.bail_if_cancelled()?;
        let plan = PairPlan::load(store, &request.base, &request.head, tags)?;
        let keys = plan
            .choices
            .batch_keys(&request.pairs, request.all_sources)?;
        Self::run(store, keys, cancel, progress, |key| {
            let pair = ReviewFoldersRequest {
                base: request.base.clone(),
                head: request.head.clone(),
                session_id: None,
                view_id: None,
            };
            let prepared = plan.stage(store, key, pair, cancel)?;
            BatchItem::stage(store, key, prepared)
        })
    }

    /// Snapshot two exact JAR paths per matching child directory. Only open
    /// the next pair after the previous archives and buffers have been dropped.
    /// # Errors
    /// Rejects unsafe paths, ambiguous selections and invalid archives.
    #[tracing::instrument(name = "stage_jar_batch", level = "info", skip_all)]
    pub fn execute_jars(
        store: &SessionStore,
        request: &ReviewBatchRequest,
        all_jars: bool,
        cancel: &CancellationScope,
        progress: impl FnMut(usize, usize, Option<&str>),
    ) -> eyre::Result<ReviewBatchReport> {
        eyre::ensure!(
            !request.all_sources,
            "Use --all-jars instead of --all-sources for JARs."
        );
        cancel.bail_if_cancelled()?;
        let plan = ReviewPairsOperation::jars(&request.base, &request.head)?;
        let keys = plan.jar_keys(&request.pairs, all_jars)?;
        let reuse = JarReuse::find(store);
        Self::run(store, keys, cancel, progress, |key| {
            let (base, head) = plan.jar_inputs(key)?;
            let request = ReviewJarsRequest {
                base,
                head,
                pair: Some(key.into()),
                session_id: None,
                view_id: None,
            };
            let inputs = JarInputs::read(store, request, cancel, |_| {})?;
            if let Some(item) = reuse.try_open(store, key, &inputs, cancel)? {
                return Ok(item);
            }
            BatchItem::stage(store, key, inputs.stage(cancel, |_| {})?)
        })
    }

    fn run(
        store: &SessionStore,
        keys: Vec<String>,
        cancel: &CancellationScope,
        mut progress: impl FnMut(usize, usize, Option<&str>),
        mut prepare: impl FnMut(&str) -> eyre::Result<BatchItem>,
    ) -> eyre::Result<ReviewBatchReport> {
        let total = keys.len();
        let mut staged = Vec::with_capacity(total);
        for (index, key) in keys.into_iter().enumerate() {
            progress(index, total, Some(&key));
            cancel.bail_if_cancelled()?;
            let item = prepare(&key).wrap_err_with(|| format!("Cannot prepare {key}"))?;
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
