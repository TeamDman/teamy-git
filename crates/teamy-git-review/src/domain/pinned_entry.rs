use super::GitObjectId;
use super::PinnedEntryKind;
use super::RepoRelativePath;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct PinnedEntry {
    pub number: usize,
    pub path: RepoRelativePath,
    pub kind: PinnedEntryKind,
    pub object_id: GitObjectId,
}
