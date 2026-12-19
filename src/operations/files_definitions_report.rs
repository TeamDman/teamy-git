use super::DefinitionMatch;
use super::DefinitionRecommendation;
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
    #[facet(default, skip_serializing_if = Option::is_none)]
    pub recommendation: Option<DefinitionRecommendation>,
    pub definitions: Vec<DefinitionMatch>,
    pub provenance: StateProvenance,
}
