use facet::Facet;

/// A numbered declaration returned by the live SFM resolver.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct SfmDefinitionCandidateSnapshot {
    pub number: usize,
    pub signature: String,
    pub path: String,
    pub line: u64,
    pub candidate_only: bool,
}
