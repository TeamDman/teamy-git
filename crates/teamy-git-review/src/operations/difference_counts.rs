use crate::domain::ChangeDifference;
use facet::Facet;

/// Counts for the Different group, before searching or paging.
#[derive(Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
pub struct DifferenceCounts {
    pub new: usize,
    pub diverged: usize,
    pub converged: usize,
    pub removed: usize,
    pub both: usize,
    pub kind: usize,
}

impl DifferenceCounts {
    pub(super) fn record(&mut self, difference: ChangeDifference) {
        let count = match difference {
            ChangeDifference::New => &mut self.new,
            ChangeDifference::Diverged => &mut self.diverged,
            ChangeDifference::Converged => &mut self.converged,
            ChangeDifference::Removed => &mut self.removed,
            ChangeDifference::Both => &mut self.both,
            ChangeDifference::Kind => &mut self.kind,
        };
        *count += 1;
    }
}
