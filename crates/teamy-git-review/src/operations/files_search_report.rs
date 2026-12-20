use super::SearchMatch;
use crate::domain::ComparisonIdentity;
use crate::domain::EolMode;
use crate::domain::FileFilter;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FilesSearchReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub comparison: ComparisonIdentity,
    pub filter: FileFilter,
    #[facet(default)]
    pub eol: EolMode,
    pub path: Option<RepoRelativePath>,
    pub matching_files: usize,
    pub files_searched: usize,
    /// Number of class listings limited by the byte or row budget.
    #[facet(default)]
    pub truncated_listings: usize,
    pub files_with_matches: usize,
    pub match_count: usize,
    pub offset: usize,
    pub limit: usize,
    pub matches: Vec<SearchMatch>,
    pub provenance: StateProvenance,
}
