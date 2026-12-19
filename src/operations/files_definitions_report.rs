use super::DefinitionMatch;
use crate::domain::ComparisonIdentity;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FilesDefinitionsReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub comparison: ComparisonIdentity,
    pub symbol: Option<String>,
    pub path: Option<RepoRelativePath>,
    pub files_searched: usize,
    pub definitions: Vec<DefinitionMatch>,
    pub provenance: StateProvenance,
}
