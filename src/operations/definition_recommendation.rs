use crate::domain::BlobId;
use crate::domain::RepoRelativePath;
use facet::Facet;
use teamy_git_decisions::Consensus;

/// Advisory only. Choice numbers refer to the unmodified declaration list.
#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct DefinitionRecommendation {
    pub from: RepoRelativePath,
    pub blob_id: BlobId,
    pub line: usize,
    pub decision: Consensus,
}
