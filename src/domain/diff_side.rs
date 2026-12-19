use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq, Copy, Hash)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum DiffSide {
    Base,
    Head,
}
