use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct SessionMarkReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub changed_count: usize,
    pub reviewed_count: usize,
    pub file_count: usize,
    pub provenance: StateProvenance,
}
