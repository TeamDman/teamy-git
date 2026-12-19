use crate::CatalogueCoverage;
use crate::CatalogueEntry;
use crate::CatalogueProvenance;
use facet::Facet;

#[derive(Facet, Debug, Clone, PartialEq, Eq)]
pub struct Catalogue {
    pub version: u32,
    pub generated_at: String,
    pub provenance: CatalogueProvenance,
    pub coverage: CatalogueCoverage,
    pub projects: Vec<CatalogueEntry>,
}
