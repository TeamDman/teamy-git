use crate::domain::DiffSide;
use crate::domain::FileChangeKind;
use crate::domain::GitObjectId;
use crate::domain::PinnedEntryKind;
use crate::domain::RepoRelativePath;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct BrowseSnapshot {
    #[facet(default)]
    pub side: DiffSide,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub commit: Option<GitObjectId>,
    #[facet(default)]
    pub query: String,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub selected_change: Option<FileChangeKind>,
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
