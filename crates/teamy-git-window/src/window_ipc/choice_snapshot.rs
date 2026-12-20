use crate::domain::ChoiceAction;
use facet::Facet;

#[derive(Clone, Debug, Default, Facet, PartialEq, Eq)]
pub struct ChoiceRequest {
    pub path: Option<String>,
    pub query: Option<String>,
    pub to: Option<String>,
    pub action: ChoiceAction,
}

#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[repr(u8)]
pub enum ChoiceKind {
    Folder,
    Repository,
    Jar,
    PullRequest,
}

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct LauncherChoice {
    /// Exact identifier accepted by --to in this list.
    pub key: String,
    /// Form value if chosen.
    pub value: String,
    pub kind: ChoiceKind,
}

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FolderLocation {
    pub path: String,
    #[facet(default)]
    pub drives: Vec<String>,
    pub parent: Option<String>,
    pub git_marker: bool,
    pub can_go_back: bool,
}

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ChoiceSnapshot {
    pub query: String,
    pub match_count: usize,
    pub selected_number: Option<usize>,
    pub selected: Option<LauncherChoice>,
    pub location: Option<FolderLocation>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub pulls: Option<PullListSnapshot>,
}

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct PathFormSnapshot {
    pub base: String,
    pub head: String,
}

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct PullListSnapshot {
    pub repository: String,
    pub loaded: usize,
    pub more: bool,
    pub title: Option<String>,
    pub head: Option<String>,
    pub base: Option<String>,
    pub draft: Option<bool>,
}
