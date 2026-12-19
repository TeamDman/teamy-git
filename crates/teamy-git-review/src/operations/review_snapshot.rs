use super::ChangedFileReport;
use super::DraftDetail;
use super::DraftListOperation;
use super::DraftLocation;
use super::DraftSummary;
use super::FilesListOperation;
use super::OperationError;
use super::SessionShowOperation;
use super::SessionShowReport;
use super::ViewShowReport;
use super::ViewShowRequest;
use crate::domain::DraftId;
use crate::domain::FileFilter;
use crate::git_review::GitReviewReader;
use crate::store::SessionStore;
use crate::store::StoredDraft;
use crate::store::StoredSession;
use std::path::Path;

/// Private reader data from one version of the session record. Only the
/// summary is suitable for ordinary command output.
#[derive(Debug)]
pub struct ReviewSnapshot {
    pub session: SessionShowReport,
    pub drafts: Vec<StoredDraft>,
}

impl ReviewSnapshot {
    /// Read the saved comparison once and use the same gix entries for
    /// checking anchors and computing the file list.
    /// # Errors
    /// Propagates store, Git and anchor verification failures.
    pub fn open(
        store: &SessionStore,
        request: ViewShowRequest,
    ) -> Result<(Self, ViewShowReport, Vec<ChangedFileReport>), OperationError> {
        let ViewShowRequest {
            session_id,
            view_id,
        } = request;
        let session = store.load_session(&session_id)?;
        let view = store.load_view(&session_id, &view_id)?;
        let (snapshot, files) = Self::compare(store, session)?;
        let report = ViewShowReport::saved(snapshot.session.session_revision, view);
        Ok((snapshot, report, files))
    }

    #[tracing::instrument(name = "list_changes", level = "info", skip_all)]
    fn compare(
        store: &SessionStore,
        session: StoredSession,
    ) -> Result<(Self, Vec<ChangedFileReport>), OperationError> {
        let (reader, changes) =
            FilesListOperation::matching_changes(&session, &FileFilter::default(), None)?;
        let drafts = DraftListOperation::summaries_from(&session, Some((&reader, &changes)))?;
        let files = FilesListOperation::summarize(&session, &reader, changes)?;
        Ok((Self::from_saved(store, session, drafts)?, files))
    }

    /// Reuse the complete, sorted list returned by `open` only while the
    /// source and pins match. A new list signals a new comparison. Draft
    /// bodies and review marks are always read from the current revision.
    /// # Errors
    /// Propagates store, Git and anchor verification failures.
    pub fn refresh(
        store: &SessionStore,
        previous: &SessionShowReport,
        files: &[ChangedFileReport],
    ) -> Result<(Self, Option<Vec<ChangedFileReport>>), OperationError> {
        let session = store.load_session(&previous.session_id)?;
        if session.source != previous.source || session.comparison != previous.comparison {
            let (snapshot, files) = Self::compare(store, session)?;
            return Ok((snapshot, Some(files)));
        }

        // Re-read pinned blobs for fresh anchors, without repeating rename
        // detection for all changed paths on every local edit.
        let mut paths = session
            .drafts
            .iter()
            .filter(|draft| draft.anchor.comparison == session.comparison)
            .map(|draft| &draft.anchor.path)
            .collect::<Vec<_>>();
        paths.sort_unstable();
        paths.dedup();
        let drafts = if paths.is_empty() {
            DraftListOperation::summaries_from(&session, None)?
        } else {
            let reader = GitReviewReader::open(Path::new(&session.source.repo_path))?;
            let entries = paths
                .into_iter()
                .filter_map(|path| {
                    files
                        .binary_search_by(|file| file.path.cmp(path))
                        .ok()
                        .map(|index| files[index].entry())
                })
                .collect::<Vec<_>>();
            DraftListOperation::summaries_from(&session, Some((&reader, &entries)))?
        };
        Ok((Self::from_saved(store, session, drafts)?, None))
    }

    fn from_saved(
        store: &SessionStore,
        session: StoredSession,
        summaries: Vec<DraftSummary>,
    ) -> Result<Self, OperationError> {
        let (session, drafts) = SessionShowOperation::with_summaries(
            store,
            session.session_id.clone(),
            session,
            summaries,
        )?;
        Ok(Self { session, drafts })
    }

    /// Return editor contents from the same revision as the draft summaries.
    #[must_use]
    pub fn detail(&self, id: &DraftId) -> Option<DraftDetail> {
        self.drafts
            .iter()
            .zip(&self.session.drafts)
            .find(|(draft, _)| &draft.draft_id == id)
            .map(|(draft, summary)| {
                DraftDetail::saved(
                    self.session.session_id.clone(),
                    self.session.session_revision,
                    draft,
                    DraftLocation {
                        staleness: summary.staleness,
                        lines: summary.lines,
                    },
                )
            })
    }
}
