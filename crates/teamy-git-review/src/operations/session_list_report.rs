use super::SessionListEntry;
use crate::domain::StateProvenance;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct SessionListReport {
    pub provenance: StateProvenance,
    pub sessions: Vec<SessionListEntry>,
}
