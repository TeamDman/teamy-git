use super::CheckFocus;
use super::CheckSummary;
use super::ReviewCheck;
use crate::domain::ComparisonIdentity;
use crate::domain::EolMode;
use crate::domain::FileFilter;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FilesChecksReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub comparison: ComparisonIdentity,
    pub filter: FileFilter,
    #[facet(default)]
    pub eol: EolMode,
    pub path: Option<RepoRelativePath>,
    pub matching_files: usize,
    pub include_new_throws: bool,
    pub skipped_throws: usize,
    pub files_checked: usize,
    pub files_with_checks: usize,
    pub topics: Vec<CheckSummary>,
    pub checks: Vec<ReviewCheck>,
    pub focus: Option<CheckFocus>,
    pub provenance: StateProvenance,
}
