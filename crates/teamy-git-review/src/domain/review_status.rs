use super::RepoRelativePath;
use arbitrary::Arbitrary;
use facet::Facet;

/// Local review progress for a changed path in one pinned comparison.
#[derive(Arbitrary, Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ReviewStatus {
    #[default]
    Pending,
    Reviewed,
}

impl ReviewStatus {
    /// Look up a path in a saved session's sorted review marks.
    #[must_use]
    pub fn for_path(path: &RepoRelativePath, reviewed: &[RepoRelativePath]) -> Self {
        if reviewed.binary_search(path).is_ok() {
            Self::Reviewed
        } else {
            Self::Pending
        }
    }
    #[must_use]
    pub const fn is_pending(&self) -> bool {
        matches!(self, Self::Pending)
    }

    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Pending => Self::Reviewed,
            Self::Reviewed => Self::Pending,
        }
    }
}
