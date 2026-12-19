use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use facet::Facet;
use teamy_git_checks::ReviewTopic;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ReviewCheck {
    /// One-based index in the original path-ordered report.
    pub number: usize,
    pub path: RepoRelativePath,
    pub change: usize,
    pub side: DiffSide,
    pub line: usize,
    pub topic: ReviewTopic,
}
