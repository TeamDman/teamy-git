use super::DraftListOperation;
use super::OperationError;
use super::SessionShowOperation;
use super::SessionShowReport;
use super::SessionUpdateComparisonRequest;
use crate::git_review::GitReviewReader;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct SessionUpdateComparisonOperation;
impl SessionUpdateComparisonOperation {
    /// # Errors
    /// Rejects unverified commits, stale revisions and store failures.
    pub fn execute(
        store: &SessionStore,
        request: SessionUpdateComparisonRequest,
    ) -> Result<SessionShowReport, OperationError> {
        let snapshot = store.load_session(&request.session_id)?;
        OperationError::check_revision(&snapshot, request.expected_revision)?;
        if snapshot.source.jars.is_some() {
            return Err(OperationError::invalid(
                "This review is a JAR snapshot. Use review jars again to compare current builds.",
            ));
        }
        if snapshot.source.folders.is_some() {
            return Err(OperationError::invalid(
                "This review is a folder snapshot. Use review folders again to compare current files.",
            ));
        }
        let reader = GitReviewReader::open_source(&snapshot.source)?;
        let comparison =
            reader.resolve_comparison(request.base, request.merge_base, request.head)?;
        let (session, ()) =
            store.mutate_session(&request.session_id, request.expected_revision, |session| {
                if session.comparison != comparison {
                    session.reviewed_files.clear();
                    session.comparison = comparison;
                }
                Ok(())
            })?;
        let views = store.list_view_ids(&request.session_id)?;
        let drafts = DraftListOperation::summaries(&session)?;
        Ok(SessionShowOperation::report(
            request.session_id,
            session,
            views,
            drafts,
        ))
    }
}
