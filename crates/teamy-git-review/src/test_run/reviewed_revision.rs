use crate::domain::BlobId;
use crate::domain::GitObjectId;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use facet::Facet;

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct ReviewedRevision {
    pub session: SessionId,
    pub path: RepoRelativePath,
    pub head: GitObjectId,
    pub blob: BlobId,
}
