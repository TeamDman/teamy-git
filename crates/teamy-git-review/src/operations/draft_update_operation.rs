use super::DraftCreateOperation;
use super::DraftStalenessEvaluator;
use super::DraftSummary;
use super::DraftUpdateReport;
use super::DraftUpdateRequest;
use super::OperationError;
use crate::domain::StateProvenance;
use crate::store::SessionStore;
use crate::store::StoreError;
use chrono::Utc;

#[derive(Debug)]
pub struct DraftUpdateOperation;
impl DraftUpdateOperation {
    /// # Errors
    /// Rejects empty text, missing drafts, Git failures and failed revisions or writes.
    pub fn execute(
        store: &SessionStore,
        request: DraftUpdateRequest,
    ) -> Result<DraftUpdateReport, OperationError> {
        DraftCreateOperation::validate_body(&request.body)?;
        let snapshot = store.load_session(&request.session_id)?;
        OperationError::check_revision(&snapshot, request.expected_revision)?;
        let draft = snapshot
            .drafts
            .iter()
            .find(|d| d.draft_id == request.draft_id)
            .ok_or_else(|| OperationError::missing("draft", &request.draft_id))?;
        let staleness = DraftStalenessEvaluator::for_draft(&snapshot, draft)?;
        let (session, draft) =
            store.mutate_session(&request.session_id, request.expected_revision, |session| {
                let draft = session
                    .drafts
                    .iter_mut()
                    .find(|d| d.draft_id == request.draft_id)
                    .ok_or_else(|| StoreError::NotFound {
                        entity: "draft".into(),
                        id: request.draft_id.to_string(),
                    })?;
                draft.body = request.body;
                draft.updated_at = Utc::now().to_rfc3339();
                Ok(DraftSummary::new(draft, staleness))
            })?;
        Ok(DraftUpdateReport {
            session_id: request.session_id,
            session_revision: session.revision,
            provenance: StateProvenance::Saved,
            draft,
        })
    }
}
