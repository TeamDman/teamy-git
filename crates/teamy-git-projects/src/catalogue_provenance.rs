use facet::Facet;

#[derive(Facet, Debug, Clone, PartialEq, Eq)]
pub struct CatalogueProvenance {
    pub executable_version: String,
    pub executable_revision: String,
    pub executable_build_unix_ms: String,
    pub cargo_home: String,
    pub include_cargo_cache: bool,
    pub author_min_commits: usize,
    pub author_scan_budget_ms: u64,
}
