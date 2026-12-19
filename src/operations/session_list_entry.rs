use crate::domain::ComparisonIdentity;
use crate::domain::ReviewSource;
use crate::domain::Revision;
use crate::domain::SessionId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct SessionListEntry {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub source: ReviewSource,
    pub comparison: ComparisonIdentity,
    pub draft_count: usize,
    #[facet(default)]
    pub reviewed_count: usize,
    pub updated_at: String,
}
