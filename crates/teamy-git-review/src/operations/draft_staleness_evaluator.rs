use super::OperationError;
use crate::domain::ChangedFile;
use crate::domain::ComparisonIdentity;
use crate::domain::DraftStaleness;
use crate::git_review::GitReviewError;
use crate::git_review::GitReviewReader;
use crate::git_review::LoadedBlobContent;
use crate::store::StoredDraft;
use crate::store::StoredSession;
use std::path::Path;

#[derive(Debug)]
pub struct DraftStalenessEvaluator;
impl DraftStalenessEvaluator {
    /// A caller without an error channel must never treat an unreadable blob as fresh.
    #[must_use]
    pub fn evaluate(
        draft: &StoredDraft,
        current_comparison: &ComparisonIdentity,
        changed_files: &[ChangedFile],
        reader: Option<&GitReviewReader>,
    ) -> DraftStaleness {
        Self::checked(draft, current_comparison, changed_files, reader).unwrap_or_else(|error| {
            tracing::warn!(draft_id=%draft.draft_id,%error,"Could not verify draft range");
            DraftStaleness::StaleRangeInvalid
        })
    }

    pub(super) fn checked(
        draft: &StoredDraft,
        current_comparison: &ComparisonIdentity,
        changed_files: &[ChangedFile],
        reader: Option<&GitReviewReader>,
    ) -> Result<DraftStaleness, GitReviewError> {
        let anchor = &draft.anchor;
        if anchor.comparison != *current_comparison {
            return Ok(DraftStaleness::StaleComparisonChanged);
        }
        let Some(file) = changed_files.iter().find(|f| f.path == anchor.path) else {
            return Ok(DraftStaleness::StaleFileMissing);
        };
        if file.blob_id(anchor.side) != Some(&anchor.blob_id) {
            return Ok(DraftStaleness::StaleBlobChanged);
        }
        if let Some(reader) = reader {
            let LoadedBlobContent::Utf8Text { text, .. } =
                reader.load_content(file, anchor.side)?
            else {
                return Ok(DraftStaleness::StaleRangeInvalid);
            };
            if !anchor
                .byte_range
                .slice_utf8(&text)
                .is_ok_and(|slice| slice == anchor.raw_source_slice)
            {
                return Ok(DraftStaleness::StaleRangeInvalid);
            }
        }
        Ok(DraftStaleness::Fresh)
    }

    pub(super) fn for_draft(
        session: &StoredSession,
        draft: &StoredDraft,
    ) -> Result<DraftStaleness, OperationError> {
        if draft.anchor.comparison != session.comparison {
            return Ok(DraftStaleness::StaleComparisonChanged);
        }
        let reader = GitReviewReader::open(Path::new(&session.source.repo_path))?;
        let entry = reader.changed_entry(&session.comparison, &draft.anchor.path)?;
        Ok(Self::checked(
            draft,
            &session.comparison,
            entry.as_slice(),
            Some(&reader),
        )?)
    }
}
