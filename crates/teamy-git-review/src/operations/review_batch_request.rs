use super::ReviewPairsOperation;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct ReviewBatchRequest {
    pub base: PathBuf,
    pub head: PathBuf,
    pub pairs: Vec<String>,
    pub all_sources: bool,
}

impl ReviewBatchRequest {
    /// Expand --all-sources once, including only observed shared src directories.
    /// The launcher keeps these exact keys until the user changes the selection.
    ///
    /// # Errors
    /// Rejects missing, duplicate or ambiguous choices before taking any snapshots.
    pub fn keys(&self) -> eyre::Result<Vec<String>> {
        let report = ReviewPairsOperation::execute(&self.base, &self.head)?;
        report.batch_keys(&self.pairs, self.all_sources)
    }
}
