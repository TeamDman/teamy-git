use arbitrary::Arbitrary;
use facet::Facet;

#[derive(Arbitrary, Clone, Debug, Default, Facet, PartialEq, Eq, Copy, Hash)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum DiffSide {
    Base,
    #[default]
    Head,
}
