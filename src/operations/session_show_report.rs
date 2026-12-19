use super::DraftSummary;
use crate::domain::ComparisonIdentity;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewSource;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct SessionShowReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub provenance: StateProvenance,
    pub source: ReviewSource,
    pub comparison: ComparisonIdentity,
    pub views: Vec<ViewId>,
    pub drafts: Vec<DraftSummary>,
    #[facet(default)]
    pub reviewed_files: Vec<RepoRelativePath>,
}
