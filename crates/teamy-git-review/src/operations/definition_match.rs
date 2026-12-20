use crate::domain::BlobId;
use crate::domain::RepoRelativePath;
use facet::Facet;
use teamy_git_symbols::Declaration;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct DefinitionMatch {
    pub path: RepoRelativePath,
    pub blob_id: BlobId,
    /// True for a declaration outside the diff, opened as a pinned preview.
    #[facet(default)]
    pub unchanged: bool,
    /// Syntax candidate in a Java source template. No target was evaluated.
    #[facet(default)]
    pub template: bool,
    #[facet(flatten)]
    pub declaration: Declaration,
}
