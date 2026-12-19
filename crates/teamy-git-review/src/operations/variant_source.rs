use crate::domain::BlobId;
use crate::domain::ComparisonIdentity;
use crate::domain::GitFileMode;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use facet::Facet;

/// A missing entry has no mode and no blob. An empty file still has both.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct VariantSource {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub comparison: ComparisonIdentity,
    pub path: RepoRelativePath,
    pub mode: Option<GitFileMode>,
    pub blob_id: Option<BlobId>,
    pub line_count: usize,
}
