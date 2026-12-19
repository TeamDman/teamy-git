use facet::Facet;

#[derive(Facet, Debug, Clone, PartialEq, Eq)]
pub struct GitTopology {
    pub worktree_root: Option<String>,
    pub git_dir: String,
    pub common_dir: String,
    pub linked_worktree: bool,
    pub bare: bool,
}
