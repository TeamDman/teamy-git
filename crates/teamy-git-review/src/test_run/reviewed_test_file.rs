use super::ReviewedRevision;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::git_review::GitReviewReader;
use crate::store::SessionStore;
use eyre::ensure;
use eyre::eyre;
use std::path::PathBuf;

#[derive(Debug)]
pub struct ReviewedTestFile {
    pub revision: ReviewedRevision,
    pub folder: PathBuf,
    pub bytes: Vec<u8>,
}

impl ReviewedTestFile {
    /// Load the pinned reviewed blob and folder root for one changed file.
    ///
    /// # Errors
    /// Rejects non-folder inputs, deleted paths, missing snapshots, and stale displayed pins.
    pub fn load(
        store: &SessionStore,
        session_id: &SessionId,
        path: &RepoRelativePath,
        displayed: Option<&ReviewedRevision>,
    ) -> eyre::Result<Self> {
        let session = store.load_session(session_id)?;
        let folders = session.source.folders.as_ref().ok_or_else(|| {
            eyre!("Test discovery requires an updated source folder, not a Git or archive snapshot")
        })?;
        let reader = GitReviewReader::open_source(&session.source)?;
        let file = reader
            .changed_entry(&session.comparison, path)?
            .ok_or_else(|| eyre!("Not a changed file in this comparison"))?;
        let blob = file
            .head_blob_id
            .ok_or_else(|| eyre!("Deleted files have no updated test source"))?;
        let bytes = reader.read_blob_bytes(&blob)?;
        let revision = ReviewedRevision {
            session: session_id.clone(),
            path: path.clone(),
            head: session.comparison.head,
            blob,
        };
        ensure!(
            displayed.is_none_or(|expected| expected == &revision),
            "The displayed review changed. Reload it before discovering tests"
        );
        Ok(Self {
            revision,
            folder: PathBuf::from(&folders.head),
            bytes,
        })
    }
}
