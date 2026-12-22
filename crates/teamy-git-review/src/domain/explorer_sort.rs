use super::FileChangeKind;
use arbitrary::Arbitrary;
use facet::Facet;

/// Ordering of changed files in the review explorer.
#[derive(Arbitrary, Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ExplorerSort {
    #[default]
    Name,
    Status,
}

impl ExplorerSort {
    #[must_use]
    pub const fn is_name(&self) -> bool {
        matches!(self, Self::Name)
    }

    /// Sort statuses in the order shown by the change filter.
    #[must_use]
    pub const fn rank(self, kind: FileChangeKind) -> u8 {
        match (self, kind) {
            (Self::Name, _) => 0,
            (Self::Status, FileChangeKind::Added) => 1,
            (Self::Status, FileChangeKind::Modified) => 2,
            (Self::Status, FileChangeKind::Deleted) => 3,
            (Self::Status, FileChangeKind::Renamed) => 4,
        }
    }
}
