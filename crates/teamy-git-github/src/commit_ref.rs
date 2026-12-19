use facet::Facet;

#[derive(Debug, Facet)]
pub(super) struct CommitRef {
    pub(super) sha: String,
}
