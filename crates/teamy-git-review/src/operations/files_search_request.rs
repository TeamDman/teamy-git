use crate::domain::EolMode;
use crate::domain::FileFilter;
use crate::domain::RepoRelativePath;
use crate::domain::SearchOptions;
use crate::domain::SessionId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FilesSearchRequest {
    pub session_id: SessionId,
    pub filter: FileFilter,
    #[facet(default)]
    pub eol: EolMode,
    pub path: Option<RepoRelativePath>,
    pub options: SearchOptions,
    pub offset: usize,
    pub limit: usize,
}
