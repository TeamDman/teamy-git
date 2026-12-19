use super::DraftListOperation;
use super::DraftSummary;
use super::OperationError;
use super::SessionShowReport;
use super::SessionShowRequest;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use crate::store::SessionStore;
use crate::store::StoredDraft;
use crate::store::StoredSession;
use std::mem;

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
            reviewed_files: session.reviewed_files,
        }
    }

    /// # Errors
    /// Propagates session, view enumeration and staleness check failures.
    pub fn execute(
        store: &SessionStore,
        request: SessionShowRequest,
    ) -> Result<SessionShowReport, OperationError> {
        Self::with_drafts(store, request).map(|(report, _)| report)
    }

    /// # Errors
    /// Propagates session read errors. Draft contents are private to the caller.
    pub fn with_drafts(
        store: &SessionStore,
        request: SessionShowRequest,
    ) -> Result<(SessionShowReport, Vec<StoredDraft>), OperationError> {
        let session = store.load_session(&request.session_id)?;
        let drafts = DraftListOperation::summaries(&session)?;
        Self::with_summaries(store, request.session_id, session, drafts)
    }

    pub(super) fn with_summaries(
        store: &SessionStore,
        session_id: SessionId,
        mut session: StoredSession,
        drafts: Vec<DraftSummary>,
    ) -> Result<(SessionShowReport, Vec<StoredDraft>), OperationError> {
        let views = store.list_view_ids(&session.session_id)?;
        let originals = mem::take(&mut session.drafts);
        Ok((Self::report(session_id, session, views, drafts), originals))
    }
}
