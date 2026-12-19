use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct BatchProgress {
    pub completed: usize,
    pub total: usize,
    /// The next folder to snapshot, or None while publishing the reviews.
    pub current_pair: Option<String>,
    pub cancelling: bool,
}

impl BatchProgress {
    #[must_use]
    pub fn can_cancel(&self) -> bool {
        !self.cancelling && self.completed < self.total
    }
}
