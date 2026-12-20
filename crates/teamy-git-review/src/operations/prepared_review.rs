use super::ReviewOpenOperation;
use super::ReviewOpenReport;
use super::ReviewOpenRequest;
use crate::domain::FolderPair;
use crate::domain::GitObjectId;
use crate::domain::JarPair;
use crate::domain::ReviewSource;
use crate::store::SessionStore;
use std::fmt;
use std::fmt::Write;
use std::time::Instant;
use tempfile::TempDir;

/// The private pack stays temporary until its session and first view have
/// been saved. Dropping a failed or cancelled comparison removes only its
/// staging directory.
#[derive(Debug)]
pub(super) struct PreparedReview {
    pub snapshot: TempDir,
    pub source: SnapshotSource,
    pub request: ReviewOpenRequest,
}

#[derive(Debug)]
pub(super) enum SnapshotSource {
    Folders(FolderPair),
    Jars(Box<JarPair>),
}

impl SnapshotSource {
    pub fn matches(&self, saved: &ReviewSource) -> bool {
        match self {
            Self::Folders(pair) => saved.folders.as_ref() == Some(pair),
            Self::Jars(pair) => saved.jars.as_ref() == Some(pair),
        }
    }
}

impl PreparedReview {
    // The private trees only include changed paths. Two pairs can have
    // identical snapshot commits but different pins or archive contents.
    pub fn identity(&self) -> Result<String, fmt::Error> {
        let base = &self.request.base;
        let head = &self.request.head;
        Ok(match &self.source {
            SnapshotSource::Folders(pair) => {
                // Preserve previous folder and release tag batch IDs.
                let mut identity = format!("{}\0{}\0{base}\0{head}", pair.base, pair.head);
                if let Some(pin) = &pair.base_git {
                    let prefix = pin.prefix.as_ref().map_or("", |p| p.as_str());
                    write!(identity, "\0{}\0{}\0{}", pin.revision, pin.commit, prefix)?;
                }
                identity
            }
            SnapshotSource::Jars(pair) => Self::jar_identity(pair, base, head),
        })
    }

    pub fn jar_identity(pair: &JarPair, base: &GitObjectId, head: &GitObjectId) -> String {
        format!(
            "jars\0{}\0{}\0{base}\0{head}\0{}\0{}",
            pair.base, pair.head, pair.inventory.base.sha256, pair.inventory.head.sha256
        )
    }

    pub(super) fn publish(self, store: &SessionStore) -> eyre::Result<ReviewOpenReport> {
        let opening = Instant::now();
        let result = ReviewOpenOperation::open(store, self.request, Some(self.source))?;
        let _saved_path = self.snapshot.keep();
        tracing::debug!(
            changed = result.file_count,
            opening_ms = opening.elapsed().as_millis(),
            "Published review snapshot"
        );
        Ok(result)
    }
}
