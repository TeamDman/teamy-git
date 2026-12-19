use super::ReviewBatchEntry;
use crate::domain::SessionId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ReviewBatchReport {
    /// Sum of changed files across all comparisons, including shared changes.
    pub file_count: usize,
    pub reviews: Vec<ReviewBatchEntry>,
}

impl ReviewBatchReport {
    #[must_use]
    pub fn session_ids(&self) -> Vec<SessionId> {
        self.reviews
            .iter()
            .map(|item| item.review.session_id.clone())
            .collect()
    }
}
