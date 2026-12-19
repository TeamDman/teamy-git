use crate::PullSummary;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct PullDetails {
    pub url: String,
    pub pull: PullSummary,
    pub merge_base: String,
}
