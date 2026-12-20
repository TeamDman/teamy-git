use super::DiffSide;
use arbitrary::Arbitrary;
use facet::Facet;

/// Where to look for source declarations within a pinned review.
#[derive(Arbitrary, Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum DefinitionScope {
    /// Try changed files first. If nothing matches, search unchanged files too.
    #[default]
    Auto,
    /// Only inspect the changes in the current comparison.
    Changed,
    /// Search both changed and unchanged files at the pinned Git head.
    Head,
    /// Search both changed and unchanged files at the comparison's merge base.
    Base,
}

impl DefinitionScope {
    /// A full-tree scope names the pin. Other scopes work on either side.
    #[must_use]
    pub const fn pinned_side(self) -> Option<DiffSide> {
        match self {
            Self::Head => Some(DiffSide::Head),
            Self::Base => Some(DiffSide::Base),
            Self::Auto | Self::Changed => None,
        }
    }
}
