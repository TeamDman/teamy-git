use super::DraftLocation;
use super::OperationError;
use crate::document::SourceLineIndex;
use crate::domain::BlobId;
use crate::domain::ChangedFile;
use crate::domain::ComparisonIdentity;
use crate::domain::DraftStaleness;
use crate::domain::GitFileMode;
use crate::git_review::GitReviewError;
use crate::git_review::GitReviewReader;
use crate::git_review::LoadedBlobContent;
use crate::store::StoredDraft;
use crate::store::StoredSession;
use std::fmt;
use std::path::Path;

/// Verify drafts in blob order so even a large review retains at most one
/// decoded blob and its line index. Each anchor still checks its own entry.
#[derive(Default)]
pub struct DraftStalenessEvaluator {
    current: Option<(BlobId, String, SourceLineIndex)>,
}

impl fmt::Debug for DraftStalenessEvaluator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DraftStalenessEvaluator")
            .finish_non_exhaustive()
    }
}

impl DraftStalenessEvaluator {
    /// A caller without an error channel must never treat an unreadable blob as fresh.
    #[must_use]
    pub fn evaluate(
        draft: &StoredDraft,
        current_comparison: &ComparisonIdentity,
        changed_files: &[ChangedFile],
        reader: Option<&GitReviewReader>,
    ) -> DraftStaleness {
        let entry = changed_files.iter().find(|f| f.path == draft.anchor.path);
        Self::default()
            .checked(draft, current_comparison, entry, reader)
            .map_or_else(
                |error| {
                    tracing::warn!(draft_id=%draft.draft_id,%error,"Could not verify draft range");
                    DraftStaleness::StaleRangeInvalid
                },
                |result| result.staleness,
            )
    }

    pub(super) fn checked(
        &mut self,
        draft: &StoredDraft,
        current_comparison: &ComparisonIdentity,
        entry: Option<&ChangedFile>,
        reader: Option<&GitReviewReader>,
    ) -> Result<DraftLocation, GitReviewError> {
        let anchor = &draft.anchor;
        let status = |s| Ok(DraftLocation::without_lines(s));
        if anchor.comparison != *current_comparison {
            return status(DraftStaleness::StaleComparisonChanged);
        }
        let Some(file) = entry else {
            return status(DraftStaleness::StaleFileMissing);
        };
        if file.blob_id(anchor.side) != Some(&anchor.blob_id) || file.old_path != anchor.old_path {
            return status(DraftStaleness::StaleBlobChanged);
        }
        if !file
            .mode(anchor.side)
            .is_some_and(GitFileMode::is_regular_file)
        {
            return status(DraftStaleness::StaleRangeInvalid);
        }
        let Some(reader) = reader else {
            return status(DraftStaleness::Fresh);
        };
        if self
            .current
            .as_ref()
            .is_none_or(|(id, ..)| id != &anchor.blob_id)
        {
            let LoadedBlobContent::Utf8Text { text, blob_id } =
                reader.load_content(file, anchor.side)?
            else {
                return status(DraftStaleness::StaleRangeInvalid);
            };
            let index = SourceLineIndex::new(&text);
            self.current = Some((blob_id, text, index));
        }
        if let Some((_, text, index)) = &self.current
            && anchor
                .byte_range
                .slice_utf8(text)
                .is_ok_and(|slice| slice == anchor.raw_source_slice)
        {
            return Ok(DraftLocation::verified(index, anchor.byte_range));
        }
        status(DraftStaleness::StaleRangeInvalid)
    }

    pub(super) fn for_draft(
        session: &StoredSession,
        draft: &StoredDraft,
    ) -> Result<DraftLocation, OperationError> {
        if draft.anchor.comparison != session.comparison {
            return Ok(DraftLocation::without_lines(
                DraftStaleness::StaleComparisonChanged,
            ));
        }
        let reader = GitReviewReader::open(Path::new(&session.source.repo_path))?;
        let entry = reader.changed_entry(&session.comparison, &draft.anchor.path)?;
        Ok(Self::default().checked(draft, &session.comparison, entry.as_ref(), Some(&reader))?)
    }
}
