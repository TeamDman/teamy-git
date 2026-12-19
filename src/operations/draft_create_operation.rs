use super::DraftCreateReport;
use super::DraftCreateRequest;
use super::DraftSummary;
use super::FilesListOperation;
use super::OperationError;
use crate::document::ReviewDocument;
use crate::domain::AnchorResolutionError;
use crate::domain::DraftId;
use crate::domain::DraftStaleness;
use crate::domain::RenderMode;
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
    /// Rejects empty text, unverified head ranges, stale revisions and failed writes.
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
        let (reader, files) = FilesListOperation::changes(&snapshot)?;
        let file = files
            .into_iter()
            .find(|file| file.path == request.path)
            .ok_or_else(|| OperationError::missing("changed file", &request.path))?;
        if file.head_blob_id.as_ref() != Some(&request.blob_id) {
            return Err(OperationError::invalid("missing or mismatched head blob"));
        }
        let text = match reader.load_head_content(&file)? {
            LoadedBlobContent::Utf8Text { text, .. } => text,
            LoadedBlobContent::NonAnchorable { reason, .. } => {
                return Err(AnchorResolutionError::NonAnchorableDocument { reason }.into());
            }
        };
        let document = ReviewDocument::from_utf8(
            file.path,
            file.old_path,
            request.blob_id,
            text,
            &file.added_lines,
            &file.deletions,
            RenderMode::PlainSource,
        );
        let mut anchor = document.build_anchor_from_byte_range(
            snapshot.source,
            snapshot.comparison,
            request.byte_range,
        )?;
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
        let summary = DraftSummary::new(&draft, DraftStaleness::Fresh);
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
