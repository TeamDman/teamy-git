use arbitrary::Arbitrary;
use facet::Facet;

/// The presentation of unfiltered changes in a saved review view.
#[derive(Arbitrary, Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ExplorerLayout {
    #[default]
    List,
    Tree,
}

impl ExplorerLayout {
    #[must_use]
    pub const fn is_list(&self) -> bool {
        matches!(self, Self::List)
    }

    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::List => Self::Tree,
            Self::Tree => Self::List,
        }
    }
}
