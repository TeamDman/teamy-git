use super::DraftListReport;
use super::DraftListRequest;
use super::DraftStalenessEvaluator;
use super::DraftSummary;
use super::FilesListOperation;
use super::OperationError;
use crate::domain::DraftStaleness;
use crate::domain::StateProvenance;
use crate::store::SessionStore;
use crate::store::StoredSession;

#[derive(Debug)]
pub struct DraftListOperation;
impl DraftListOperation {
    pub(super) fn summaries(session: &StoredSession) -> Result<Vec<DraftSummary>, OperationError> {
        let current = session
            .drafts
            .iter()
            .any(|draft| draft.anchor.comparison == session.comparison)
            .then(|| FilesListOperation::changes(session))
            .transpose()?;
        let mut summaries = Vec::with_capacity(session.drafts.len());
        for draft in &session.drafts {
            let staleness = if let Some((reader, files)) = &current {
                DraftStalenessEvaluator::checked(draft, &session.comparison, files, Some(reader))?
            } else {
                DraftStaleness::StaleComparisonChanged
            };
            summaries.push(DraftSummary::new(draft, staleness));
        }
        Ok(summaries)
    }

    /// # Errors
    /// Propagates session and Git verification failures.
    pub fn execute(
        store: &SessionStore,
        request: DraftListRequest,
    ) -> Result<DraftListReport, OperationError> {
        let session = store.load_session(&request.session_id)?;
        Ok(DraftListReport {
            session_id: request.session_id,
            session_revision: session.revision,
            provenance: StateProvenance::Saved,
            drafts: Self::summaries(&session)?,
        })
    }
}
