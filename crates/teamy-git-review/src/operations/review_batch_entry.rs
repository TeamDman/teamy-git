use super::ReviewOpenReport;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ReviewBatchEntry {
    pub pair: String,
    pub reused: bool,
    #[facet(flatten)]
    pub review: ReviewOpenReport,
}
