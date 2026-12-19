use super::CommitSummary;
use crate::domain::GitObjectId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct RepoInspectReport {
    pub repo_path: String,
    pub branch: Option<String>,
    pub references: Vec<String>,
    pub commits: Vec<CommitSummary>,
    pub next: Option<GitObjectId>,
}
