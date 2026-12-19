use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FolderEntry {
    pub name: String,
    /// An inexpensive hint for the picker. Only opening a repository can
    /// confirm that its metadata really describes a valid local repository.
    pub git_marker: bool,
}
