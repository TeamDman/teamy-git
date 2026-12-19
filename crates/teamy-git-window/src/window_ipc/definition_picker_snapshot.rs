use crate::domain::RepoRelativePath;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct DefinitionPickerSnapshot {
    pub symbol: Option<String>,
    pub path: Option<RepoRelativePath>,
    pub files_searched: usize,
    pub match_count: usize,
    pub selected_number: Option<usize>,
    #[facet(default)]
    pub suggested_number: Option<usize>,
    #[facet(default)]
    pub ranked: bool,
}
