use super::OperationError;
use super::SessionListEntry;
use super::SessionListReport;
use crate::domain::StateProvenance;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct SessionListOperation;
impl SessionListOperation {
    /// # Errors
    /// Propagates enumeration and session read failures.
    pub fn execute(store: &SessionStore) -> Result<SessionListReport, OperationError> {
        let mut sessions = Vec::new();
        for session_id in store.list_session_ids()? {
            let session = store.load_session(&session_id)?;
            sessions.push(SessionListEntry {
                session_id,
                session_revision: session.revision,
                source: session.source,
                comparison: session.comparison,
                draft_count: session.drafts.len(),
                reviewed_count: session.reviewed_files.len(),
                updated_at: session.updated_at,
            });
        }
        Ok(SessionListReport {
            sessions,
            provenance: StateProvenance::Saved,
        })
    }
}
