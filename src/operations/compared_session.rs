use crate::domain::ComparisonIdentity;
use crate::domain::Revision;
use crate::domain::SessionId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ComparedSession {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub comparison: ComparisonIdentity,
    pub file_count: usize,
}
