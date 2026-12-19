use super::commit_ref::CommitRef;
use facet::Facet;

#[derive(Debug, Facet)]
pub(super) struct Comparison {
    pub(super) base_commit: CommitRef,
    pub(super) merge_base_commit: CommitRef,
}
