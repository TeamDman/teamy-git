use super::ReviewFoldersOperation;
use super::ReviewFoldersRequest;
use super::ReviewPairsOperation;
use super::ReviewPairsReport;
use super::TagMatching;
use super::prepared_folder_review::PreparedFolderReview;
use crate::git_review::GitReviewReader;
use crate::store::SessionStore;
use std::path::Path;
use std::path::PathBuf;
use teamy_cancellation::CancellationScope;

/// Capture the input roots and all matched Git pins before reading the first
/// source file. Recheck filesystem components as each item is staged.
#[derive(Debug)]
pub(super) struct PairPlan {
    pub choices: ReviewPairsReport,
    base: PathBuf,
    head: PathBuf,
    reader: Option<GitReviewReader>,
}

impl PairPlan {
    pub fn load(
        store: &SessionStore,
        base: &Path,
        head: &Path,
        tags: Option<&TagMatching>,
    ) -> eyre::Result<Self> {
        let base = ReviewFoldersOperation::directory(base)?;
        let head = ReviewFoldersOperation::directory(head)?;
        ReviewFoldersOperation::snapshot_root(store, &base, &head)?;
        let (choices, reader) = ReviewPairsOperation::plan(&base, &head, tags)?;
        Ok(Self {
            choices,
            base,
            head,
            reader,
        })
    }

    pub fn stage(
        &self,
        store: &SessionStore,
        key: &str,
        mut request: ReviewFoldersRequest,
        cancel: &CancellationScope,
    ) -> eyre::Result<PreparedFolderReview> {
        cancel.bail_if_cancelled()?;
        let pin = self.choices.resolve(key)?.base_git;
        let key = key.replace('\\', "/");
        request.head = ReviewPairsOperation::selected(&self.head, &key)?;
        let input = match (&self.reader, pin) {
            (Some(reader), Some(pin)) => Some((reader, pin)),
            (None, None) => {
                request.base = ReviewPairsOperation::selected(&self.base, &key)?;
                None
            }
            _ => {
                eyre::bail!("Missing the matching Git baseline for {key}.");
            }
        };
        ReviewFoldersOperation::stage(store, request, input, cancel)
    }
}
