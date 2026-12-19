use crate::domain::PinnedEntryKind;
use crate::domain::RepoRelativePath;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct BrowseSnapshot {
    pub directory: Option<RepoRelativePath>,
    pub recursive: bool,
    pub changed_paths_only: bool,
    pub offset: usize,
    pub match_count: usize,
    pub visible_count: usize,
    pub selected_number: Option<usize>,
    pub selected_path: Option<RepoRelativePath>,
    pub selected_kind: Option<PinnedEntryKind>,
}
