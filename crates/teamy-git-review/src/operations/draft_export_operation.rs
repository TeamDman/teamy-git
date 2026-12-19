use super::DraftExportReport;
use super::DraftExportRequest;
use super::DraftListOperation;
use super::DraftMarkdown;
use super::OperationError;
use crate::domain::DraftStaleness;
use crate::domain::StateProvenance;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct DraftExportOperation;

impl DraftExportOperation {
    /// Read saved comments and validate all anchors against the same pins.
    /// Draft text is only returned in response to an explicit export.
    /// # Errors
    /// Reports missing sessions, conflicting revisions or unavailable objects.
    #[tracing::instrument(name = "prepare_draft_export", level = "info", skip_all)]
    pub fn execute(
        store: &SessionStore,
        request: &DraftExportRequest,
    ) -> Result<DraftExportReport, OperationError> {
        let session = store.load_session(&request.session_id)?;
        if let Some(revision) = request.if_revision {
            OperationError::check_revision(&session, revision)?;
        }
        let summaries = DraftListOperation::summaries(&session)?;
        let draft_count = summaries.len();
        let stale_count = summaries
            .iter()
            .filter(|d| d.staleness != DraftStaleness::Fresh)
            .count();
        let exported_count = if request.include_stale {
            draft_count
        } else {
            draft_count - stale_count
        };
        let markdown = DraftMarkdown::render(&session, &summaries, request);
        Ok(DraftExportReport {
            session_id: session.session_id,
            session_revision: session.revision,
            provenance: StateProvenance::Saved,
            draft_count,
            stale_count,
            exported_count,
            include_quotes: request.include_quotes,
            include_stale: request.include_stale,
            markdown,
        })
    }
}
