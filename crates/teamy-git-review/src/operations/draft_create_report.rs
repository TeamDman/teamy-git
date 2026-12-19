use super::DraftSummary;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct DraftCreateReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub provenance: StateProvenance,
    pub draft: DraftSummary,
}
