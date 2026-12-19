use crate::CargoCacheKind;
use crate::DiscoveredProject;
use crate::GitTopology;
use crate::MarkerEvidence;
use facet::Facet;

#[derive(Facet, Debug, Clone, PartialEq, Eq)]
pub struct CatalogueEntry {
    pub project: DiscoveredProject,
    pub markers: Vec<MarkerEvidence>,
    pub source_kind: String,
    pub cache_kind: Option<CargoCacheKind>,
    pub repository_url_hints: Vec<String>,
    pub visibility: String,
    pub topology: Vec<GitTopology>,
    pub containing_checkout: Option<String>,
    pub unknowns: Vec<String>,
}
