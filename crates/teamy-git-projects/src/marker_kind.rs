use facet::Facet;

#[derive(Facet, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
#[facet(rename_all = "snake_case")]
pub enum MarkerKind {
    GitDirectory,
    GitFile,
    CargoManifest,
}
