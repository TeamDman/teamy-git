use crate::domain::ComparisonIdentity;
use crate::domain::ReviewSource;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ReviewOpenReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub provenance: StateProvenance,
    pub view_id: ViewId,
    pub view_revision: Revision,
    pub source: ReviewSource,
    pub comparison: ComparisonIdentity,
    pub file_count: usize,
}
