use super::DraftListReport;
use super::DraftListRequest;
use super::DraftStalenessEvaluator;
use super::DraftSummary;
use super::FilesListOperation;
use super::OperationError;
use crate::domain::ChangedFile;
use crate::domain::DraftStaleness;
use crate::domain::StateProvenance;
use crate::git_review::GitReviewReader;
use crate::store::SessionStore;
use crate::store::StoredSession;

#[derive(Debug)]
pub struct DraftListOperation;
impl DraftListOperation {
    pub(super) fn summaries(session: &StoredSession) -> Result<Vec<DraftSummary>, OperationError> {
        if let [draft] = session.drafts.as_slice() {
            let status = DraftStalenessEvaluator::for_draft(session, draft)?;
            return Ok(vec![DraftSummary::new(draft, status)]);
        }
        let current = session
            .drafts
            .iter()
            .any(|draft| draft.anchor.comparison == session.comparison)
            .then(|| FilesListOperation::changes(session))
            .transpose()?;
        Self::summaries_from(
            session,
            current
                .as_ref()
                .map(|(reader, files)| (reader, files.as_slice())),
        )
    }

    pub(super) fn summaries_from(
        session: &StoredSession,
        current: Option<(&GitReviewReader, &[ChangedFile])>,
    ) -> Result<Vec<DraftSummary>, OperationError> {
        let mut summaries = Vec::with_capacity(session.drafts.len());
        for draft in &session.drafts {
            let staleness = if let Some((reader, files)) = current {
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
