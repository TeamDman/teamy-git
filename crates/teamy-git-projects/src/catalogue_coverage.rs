use facet::Facet;

#[derive(Facet, Debug, Clone, PartialEq, Eq)]
pub struct CatalogueCoverage {
    pub backend: String,
    pub index_freshness: String,
    pub index_completeness: String,
    pub bare_repository_discovery: String,
    pub author_completeness: String,
    pub classification: String,
    pub limitations: Vec<String>,
}
