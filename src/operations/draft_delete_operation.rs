use super::DraftDeleteReport;
use super::DraftDeleteRequest;
use super::OperationError;
use crate::domain::StateProvenance;
use crate::store::SessionStore;
use crate::store::StoreError;

#[derive(Debug)]
pub struct DraftDeleteOperation;
impl DraftDeleteOperation {
    /// # Errors
    /// Rejects missing drafts, stale revisions and failed writes.
    pub fn execute(
        store: &SessionStore,
        request: DraftDeleteRequest,
    ) -> Result<DraftDeleteReport, OperationError> {
        let (session, ()) = store
            .mutate_session(&request.session_id, request.expected_revision, |session| {
                let index = session
                    .drafts
                    .iter()
                    .position(|d| d.draft_id == request.draft_id)
                    .ok_or_else(|| StoreError::NotFound {
                        entity: "draft".into(),
                        id: request.draft_id.to_string(),
                    })?;
                session.drafts.remove(index);
                Ok(())
            })
            .map_err(|error| match error {
                StoreError::NotFound { entity, id } if entity == "draft" => {
                    OperationError::NotFound { entity, id }
                }
                other => other.into(),
            })?;
        Ok(DraftDeleteReport {
            session_id: request.session_id,
            session_revision: session.revision,
            provenance: StateProvenance::Saved,
            draft_id: request.draft_id,
        })
    }
}
