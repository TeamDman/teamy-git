use super::DraftCreateReport;
use super::DraftCreateRequest;
use super::DraftLocation;
use super::DraftSummary;
use super::FilesListOperation;
use super::OperationError;
use crate::document::SourceLineIndex;
use crate::domain::AnchorResolutionError;
use crate::domain::AnchorText;
use crate::domain::DiffSide;
use crate::domain::DraftId;
use crate::domain::StateProvenance;
use crate::git_review::LoadedBlobContent;
use crate::store::SessionStore;
use crate::store::StoredDraft;
use chrono::Utc;

#[derive(Debug)]
pub struct DraftCreateOperation;
impl DraftCreateOperation {
    pub(super) fn validate_body(body: &str) -> Result<(), OperationError> {
        if body.trim().is_empty() {
            return Err(OperationError::invalid("empty draft body"));
        }
        Ok(())
    }

    /// # Errors
    /// Rejects empty text, unverified blob ranges, stale revisions and failed writes.
    pub fn execute(
        store: &SessionStore,
        request: DraftCreateRequest,
    ) -> Result<DraftCreateReport, OperationError> {
        Self::validate_body(&request.body)?;
        if request
            .rendered_quote
            .as_ref()
            .is_some_and(|s| s.trim().is_empty())
        {
            return Err(OperationError::invalid("empty rendered quote"));
        }
        let snapshot = store.load_session(&request.session_id)?;
        OperationError::check_revision(&snapshot, request.expected_revision)?;
        let (reader, file) = FilesListOperation::change(&snapshot, &request.path)?;
        if file.blob_id(request.side) != Some(&request.blob_id) {
            return Err(OperationError::invalid(match request.side {
                DiffSide::Head => "missing or mismatched head blob",
                DiffSide::Base => "missing or mismatched base blob",
            }));
        }
        let text = match reader.load_content(&file, request.side)? {
            LoadedBlobContent::Utf8Text { text, .. } => text,
            LoadedBlobContent::NonAnchorable { reason, .. } => {
                return Err(AnchorResolutionError::NonAnchorableDocument { reason }.into());
            }
        };
        let mut anchor = AnchorText {
            path: &file.path,
            old_path: file.old_path.as_ref(),
            side: request.side,
            blob_id: &request.blob_id,
            text: &text,
        }
        .resolve(snapshot.source, snapshot.comparison, request.byte_range)?;
        if let Some(quote) = request.rendered_quote {
            anchor.rendered_quote = quote;
        }
        let now = Utc::now().to_rfc3339();
        let draft = StoredDraft {
            draft_id: DraftId::generate().map_err(OperationError::invalid)?,
            anchor,
            body: request.body,
            created_at: now.clone(),
            updated_at: now,
        };
        let summary = DraftSummary::new(
            &draft,
            DraftLocation::verified(&SourceLineIndex::new(&text), draft.anchor.byte_range),
        );
        let (session, ()) =
            store.mutate_session(&request.session_id, request.expected_revision, |session| {
                session.drafts.push(draft);
                Ok(())
            })?;
        tracing::info!(
            session_id = %request.session_id,
            draft_id = %summary.draft_id,
            path = %summary.path,
            session_revision = %session.revision,
            "saved local review draft"
        );
        Ok(DraftCreateReport {
            session_id: request.session_id,
            session_revision: session.revision,
            provenance: StateProvenance::Saved,
            draft: summary,
        })
    }
}
