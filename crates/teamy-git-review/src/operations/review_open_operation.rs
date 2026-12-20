use super::OperationError;
use super::ReviewOpenReport;
use super::ReviewOpenRequest;
use super::ViewOpenOperation;
use super::prepared_review::SnapshotSource;
use crate::domain::ReviewSource;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use crate::git_review::GitReviewReader;
use crate::store::CURRENT_SCHEMA_VERSION;
use crate::store::SessionStore;
use crate::store::StoredSession;
use chrono::Utc;

#[derive(Debug)]
pub struct ReviewOpenOperation;
impl ReviewOpenOperation {
    /// # Errors
    /// Propagates invalid sources, Git comparison failures and store creation errors.
    pub fn execute(
        store: &SessionStore,
        request: ReviewOpenRequest,
    ) -> Result<ReviewOpenReport, OperationError> {
        Self::open(store, request, None)
    }
    pub(super) fn open(
        store: &SessionStore,
        request: ReviewOpenRequest,
        snapshot: Option<SnapshotSource>,
    ) -> Result<ReviewOpenReport, OperationError> {
        let (folders, jars) = match snapshot {
            Some(SnapshotSource::Folders(pair)) => (Some(pair), None),
            Some(SnapshotSource::Jars(pair)) => (None, Some(pair)),
            None => (None, None),
        };
        let reader = GitReviewReader::open(&request.repo_path)?.for_jars(jars.as_deref());
        let source = ReviewSource {
            repo_path: reader
                .repo_path()
                .to_str()
                .ok_or_else(|| OperationError::invalid("repository path is not UTF-8"))?
                .into(),
            remote_url: request.remote_url,
            pr_number: request.pr_number,
            folders,
            jars,
        };
        source.validate().map_err(OperationError::invalid)?;
        let comparison =
            reader.resolve_comparison(request.base, request.merge_base, request.head)?;
        let files = reader.changed_entries(&comparison)?;
        if let Some(pair) = &source.jars
            && pair.counts.total() != files.len()
        {
            return Err(OperationError::invalid(
                "JAR inventory and pinned paths disagree",
            ));
        }
        let now = Utc::now().to_rfc3339();
        let session = StoredSession {
            schema_version: CURRENT_SCHEMA_VERSION,
            session_id: match request.session_id {
                Some(id) => id,
                None => SessionId::generate().map_err(OperationError::invalid)?,
            },
            revision: Revision::INITIAL,
            created_at: now.clone(),
            updated_at: now,
            source,
            comparison,
            drafts: Vec::new(),
            reviewed_files: Vec::new(),
        };
        let view = ViewOpenOperation::initial(
            session.session_id.clone(),
            request.view_id.unwrap_or_else(ViewId::default_view),
            &files,
            session.source.jars.as_deref(),
        );
        store.create_session(&session, &view)?;
        Ok(ReviewOpenReport {
            session_id: session.session_id,
            view_id: view.view_id,
            session_revision: session.revision,
            view_revision: view.revision,
            source: session.source,
            comparison: session.comparison,
            file_count: files.len(),
            provenance: StateProvenance::Saved,
        })
    }
}
