use super::DraftDetail;
use super::DraftGetRequest;
use super::DraftStalenessEvaluator;
use super::OperationError;
use crate::domain::StateProvenance;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct DraftGetOperation;
impl DraftGetOperation {
    /// # Errors
    /// Reports missing drafts, session read failures and Git verification errors.
    pub fn execute(
        store: &SessionStore,
        request: DraftGetRequest,
    ) -> Result<DraftDetail, OperationError> {
        let session = store.load_session(&request.session_id)?;
        let draft = session
            .drafts
            .iter()
            .find(|d| d.draft_id == request.draft_id)
            .ok_or_else(|| OperationError::missing("draft", &request.draft_id))?;
        let staleness = DraftStalenessEvaluator::for_draft(&session, draft)?;
        Ok(DraftDetail {
            session_id: request.session_id,
            session_revision: session.revision,
            provenance: StateProvenance::Saved,
            draft_id: request.draft_id,
            staleness,
            anchor: draft.anchor.clone(),
            body: draft.body.clone(),
            created_at: draft.created_at.clone(),
            updated_at: draft.updated_at.clone(),
        })
    }
}
