use super::DraftListReport;
use super::DraftListRequest;
use super::DraftLocation;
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
use std::path::Path;

#[derive(Debug)]
pub struct DraftListOperation;
impl DraftListOperation {
    #[tracing::instrument(name = "summarize_drafts", level = "info", skip_all)]
    pub(super) fn summaries(session: &StoredSession) -> Result<Vec<DraftSummary>, OperationError> {
        let mut paths = session
            .drafts
            .iter()
            .filter(|draft| draft.anchor.comparison == session.comparison)
            .map(|draft| &draft.anchor.path);
        let Some(first) = paths.next() else {
            return Self::summaries_from(session, None);
        };
        if paths.all(|path| path == first) {
            // Multiple comments on one file need just one path lookup. Keep
            // gix rename detection for an added or deleted path.
            let reader = GitReviewReader::open(Path::new(&session.source.repo_path))?;
            let entry = reader.changed_entry(&session.comparison, first)?;
            return Self::summaries_from(session, Some((&reader, entry.as_slice())));
        }
        let (reader, files) = FilesListOperation::changes(session)?;
        Self::summaries_from(session, Some((&reader, &files)))
    }

    #[tracing::instrument(name = "verify_draft_anchors", level = "info", skip_all)]
    pub(super) fn summaries_from(
        session: &StoredSession,
        current: Option<(&GitReviewReader, &[ChangedFile])>,
    ) -> Result<Vec<DraftSummary>, OperationError> {
        let mut verifier = DraftStalenessEvaluator::default();
        let mut order: Vec<_> = session.drafts.iter().enumerate().collect();
        order.sort_unstable_by_key(|(_, d)| &d.anchor.blob_id);
        let mut summaries = Vec::with_capacity(order.len());
        for (i, draft) in order {
            let location = if let Some((reader, files)) = current {
                // Both comparison entries and refreshed draft paths are sorted.
                let file = files
                    .binary_search_by(|f| f.path.cmp(&draft.anchor.path))
                    .ok()
                    .map(|index| &files[index]);
                verifier.checked(draft, &session.comparison, file, Some(reader))?
            } else {
                DraftLocation::without_lines(DraftStaleness::StaleComparisonChanged)
            };
            summaries.push((i, DraftSummary::new(draft, location)));
        }
        // Reports and the live editor zip these summaries with stored drafts.
        summaries.sort_unstable_by_key(|(i, _)| *i);
        Ok(summaries.into_iter().map(|(_, summary)| summary).collect())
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
