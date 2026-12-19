use crate::domain::ReviewStatus;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ReviewProgress {
    pub file_count: usize,
    pub reviewed_count: usize,
    pub selected: Option<ReviewStatus>,
}
