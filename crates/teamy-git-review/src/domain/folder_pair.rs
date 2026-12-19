use super::FolderRevision;
use facet::Facet;

/// Original locations for an immutable folder comparison. Only the snapshot
/// repository supplies review content after the comparison is opened.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FolderPair {
    pub base: String,
    pub head: String,
    /// If present, base identifies a repository and this pin replaces its working tree.
    #[facet(default)]
    pub base_git: Option<FolderRevision>,
}
