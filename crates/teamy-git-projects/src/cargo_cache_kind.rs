use facet::Facet;
/// How an indexed source location relates to the resolved Cargo home.
#[derive(Facet, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
#[facet(rename_all = "snake_case")]
pub enum CargoCacheKind {
    RegistrySource,
    GitCheckout,
    OtherCargoHomeLocation,
}
