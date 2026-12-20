use crate::domain::DefinitionScope;
use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::operations::DefinitionMatch;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct DefinitionPickerSnapshot {
    pub symbol: Option<String>,
    pub path: Option<RepoRelativePath>,
    pub files_searched: usize,
    #[facet(default)]
    pub scope: DefinitionScope,
    #[facet(default)]
    pub side: DiffSide,
    #[facet(default)]
    pub searched_unchanged: bool,
    #[facet(default)]
    pub skipped_unchanged: usize,
    #[facet(default, skip_serializing_if = Option::is_none)]
    pub selected: Option<Box<DefinitionMatch>>,
    #[facet(default)]
    pub total_count: usize,
    #[facet(default, skip_serializing_if = Option::is_none)]
    pub outline_query: Option<String>,
    pub match_count: usize,
    pub selected_number: Option<usize>,
    #[facet(default)]
    pub suggested_number: Option<usize>,
    #[facet(default)]
    pub ranked: bool,
}
