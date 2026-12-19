use super::LinkStatus;
use arbitrary::Arbitrary;
use facet::Facet;

#[derive(Arbitrary, Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum LinkFilter {
    #[default]
    All,
    Verified,
    Problems,
    Unchecked,
}

impl LinkFilter {
    #[must_use]
    pub fn accepts(self, status: LinkStatus) -> bool {
        match self {
            Self::All => true,
            Self::Verified => status == LinkStatus::Verified,
            Self::Problems => status.is_problem(),
            Self::Unchecked => status != LinkStatus::Verified && !status.is_problem(),
        }
    }
}
