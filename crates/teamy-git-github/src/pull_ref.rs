use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct PullRef {
    pub sha: String,
    pub label: String,
}
