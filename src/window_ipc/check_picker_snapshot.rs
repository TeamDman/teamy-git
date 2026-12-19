use crate::domain::RepoRelativePath;
use crate::operations::CheckSummary;
use crate::operations::ReviewCheck;
use facet::Facet;
use teamy_git_checks::ReviewTopic;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct CheckPickerSnapshot {
    pub path: Option<RepoRelativePath>,
    pub matching_files: usize,
    pub topics: Vec<CheckSummary>,
    pub files_checked: usize,
    pub total_count: usize,
    pub visible_count: usize,
    pub selected: Option<ReviewCheck>,
    pub selected_number: Option<usize>,
    pub topic: Option<ReviewTopic>,
    pub include_new_throws: bool,
    pub skipped_throws: usize,
    pub focused: bool,
    pub suggested_topic: Option<ReviewTopic>,
}
