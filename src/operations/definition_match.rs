use crate::domain::BlobId;
use crate::domain::RepoRelativePath;
use facet::Facet;
use teamy_git_symbols::Declaration;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct DefinitionMatch {
    pub path: RepoRelativePath,
    pub blob_id: BlobId,
    #[facet(flatten)]
    pub declaration: Declaration,
}
