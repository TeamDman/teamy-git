use super::DiffSide;
use super::GitObjectId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ComparisonIdentity {
    pub base: GitObjectId,
    pub merge_base: GitObjectId,
    pub head: GitObjectId,
}

impl ComparisonIdentity {
    /// The left side in a three-dot review is the merge base. A branch tip
    /// might already have advanced beyond the change under review.
    #[must_use]
    pub const fn commit(&self, side: DiffSide) -> &GitObjectId {
        match side {
            DiffSide::Base => &self.merge_base,
            DiffSide::Head => &self.head,
        }
    }
}
