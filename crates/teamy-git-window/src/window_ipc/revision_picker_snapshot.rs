use crate::domain::GitObjectId;
use crate::domain::RevisionKind;
use crate::domain::RevisionPickerAction;
use crate::operations::CommitSummary;
use facet::Facet;

#[derive(Clone, Debug, Default, Facet, PartialEq, Eq)]
pub struct RevisionPickerRequest {
    pub kind: Option<RevisionKind>,
    pub query: Option<String>,
    pub to: Option<String>,
    pub action: RevisionPickerAction,
}

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct RevisionChoice {
    pub kind: RevisionKind,
    /// Full reference name or full commit ID.
    pub value: String,
    pub commit: Option<CommitSummary>,
    /// Missing for references, roots and shallow boundaries.
    pub first_parent: Option<GitObjectId>,
}

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct RevisionPickerSnapshot {
    pub repo_path: String,
    pub from: String,
    pub query: String,
    pub kind: RevisionKind,
    pub match_count: usize,
    pub selected_number: Option<usize>,
    pub selected: Option<RevisionChoice>,
    pub loaded_commits: usize,
    pub next: Option<GitObjectId>,
}

/// The actual input expressions remain editable until the review is opened.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct CommitFormSnapshot {
    pub repo: String,
    pub base: String,
    pub head: String,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub base_commit: Option<CommitSummary>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub head_commit: Option<CommitSummary>,
}
