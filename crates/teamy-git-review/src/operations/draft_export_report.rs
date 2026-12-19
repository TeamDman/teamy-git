use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use facet::Facet;
use std::fmt;

#[derive(Clone, Facet, PartialEq, Eq)]
pub struct DraftExportReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub provenance: StateProvenance,
    pub draft_count: usize,
    pub stale_count: usize,
    pub exported_count: usize,
    pub include_quotes: bool,
    pub include_stale: bool,
    pub markdown: String,
}

impl fmt::Debug for DraftExportReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DraftExportReport")
            .field("session_id", &self.session_id)
            .field("session_revision", &self.session_revision)
            .field("exported_count", &self.exported_count)
            .field("markdown", &"<redacted>")
            .finish_non_exhaustive()
    }
}
