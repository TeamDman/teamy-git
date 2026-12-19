use super::DraftListOperation;
use super::DraftSummary;
use super::OperationError;
use super::SessionShowReport;
use super::SessionShowRequest;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use crate::store::SessionStore;
use crate::store::StoredSession;

#[derive(Debug)]
pub struct SessionShowOperation;
impl SessionShowOperation {
    pub(super) fn report(
        session_id: SessionId,
        session: StoredSession,
        views: Vec<ViewId>,
        drafts: Vec<DraftSummary>,
    ) -> SessionShowReport {
        SessionShowReport {
            session_id,
            session_revision: session.revision,
            provenance: StateProvenance::Saved,
            source: session.source,
            comparison: session.comparison,
            views,
            drafts,
        }
    }

    /// # Errors
    /// Propagates session, view enumeration and staleness check failures.
    pub fn execute(
        store: &SessionStore,
        request: SessionShowRequest,
    ) -> Result<SessionShowReport, OperationError> {
        let session = store.load_session(&request.session_id)?;
        let views = store.list_view_ids(&request.session_id)?;
        let drafts = DraftListOperation::summaries(&session)?;
        Ok(Self::report(request.session_id, session, views, drafts))
    }
}
