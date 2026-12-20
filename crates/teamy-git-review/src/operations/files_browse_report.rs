use crate::domain::DiffSide;
use crate::domain::GitObjectId;
use crate::domain::PinnedEntry;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FilesBrowseReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    /// The review head, regardless of which tree was requested.
    pub head: GitObjectId,
    pub side: DiffSide,
    /// The commit whose tree supplied these entries.
    pub commit: GitObjectId,
    pub changed_paths_only: bool,
    pub directory: Option<RepoRelativePath>,
    pub query: String,
    pub recursive: bool,
    pub offset: usize,
    pub limit: usize,
    pub match_count: usize,
    /// Non-regular entries or unrepresentable Git names, excluding directories.
    pub skipped: usize,
    pub entries: Vec<PinnedEntry>,
    pub provenance: StateProvenance,
}
