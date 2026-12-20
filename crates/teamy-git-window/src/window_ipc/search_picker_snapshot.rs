use crate::domain::DiffSide;
use crate::domain::JarKind;
use crate::domain::RepoRelativePath;
use facet::Facet;

/// Live result metadata excludes search text and source excerpts.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct SearchPickerSnapshot {
    pub side: Option<DiffSide>,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub changes_only: bool,
    pub match_count: Option<usize>,
    pub matching_files: usize,
    pub files_searched: usize,
    pub files_with_matches: usize,
    pub offset: usize,
    #[facet(default)]
    pub truncated_listings: usize,
    /// Generated listing used for the selected occurrence, if any.
    #[facet(default, skip_serializing_if=Option::is_none)]
    pub listing: Option<JarKind>,
    pub visible_count: usize,
    pub selected_number: Option<usize>,
    pub selected_path: Option<RepoRelativePath>,
    pub base_line: Option<usize>,
    pub head_line: Option<usize>,
    pub column: Option<usize>,
}
