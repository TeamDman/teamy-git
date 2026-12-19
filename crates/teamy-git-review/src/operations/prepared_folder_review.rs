use super::ReviewOpenOperation;
use super::ReviewOpenReport;
use super::ReviewOpenRequest;
use crate::domain::FolderPair;
use crate::store::SessionStore;
use std::time::Instant;
use tempfile::TempDir;

/// The private pack stays temporary until its session and first view have
/// been saved. Dropping a failed or cancelled comparison removes only its
/// staging directory.
#[derive(Debug)]
pub(super) struct PreparedFolderReview {
    pub snapshot: TempDir,
    pub pair: FolderPair,
    pub request: ReviewOpenRequest,
}

impl PreparedFolderReview {
    pub(super) fn publish(self, store: &SessionStore) -> eyre::Result<ReviewOpenReport> {
        let opening = Instant::now();
        let result = ReviewOpenOperation::open(store, self.request, Some(self.pair), None)?;
        let _saved_path = self.snapshot.keep();
        tracing::debug!(
            changed = result.file_count,
            opening_ms = opening.elapsed().as_millis(),
            "Pinned folder comparison"
        );
        Ok(result)
    }
}
