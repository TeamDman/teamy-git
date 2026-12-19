use super::FilesListOperation;
use super::FilesPreviewOperation;
use super::FilesVariantsReport;
use super::FilesVariantsRequest;
use super::OperationError as Error;
use super::VariantSource;
use super::VariantSummary;
use crate::document::SourceDiff;
use crate::domain::DiffSide;
use crate::domain::LineRange;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::git_review::FileHunkSummary;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct FilesVariantsOperation;

impl FilesVariantsOperation {
    /// Compare the same side of two changes. Unified 'base' numbers refer to
    /// the left session. 'head' numbers always refer to the right session.
    /// # Errors
    /// Fails if either pin, path or text is unavailable.
    pub fn execute(
        store: &SessionStore,
        request: &FilesVariantsRequest,
    ) -> Result<FilesVariantsReport, Error> {
        let (summary, source) = Self::load(store, request)?;
        let (lines, split_rows) = source.into_rows(request.options.context, request.options.split);
        Ok(FilesVariantsReport {
            same_entry: summary.same_entry(),
            summary,
            lines,
            split_rows,
            provenance: StateProvenance::Saved,
        })
    }

    /// Load the full source for interactive navigation. The caller can change
    /// context or layout without reading either repository a second time.
    /// # Errors
    /// Rejects repeated sessions, unchanged paths and unsupported content.
    #[tracing::instrument(name = "compare_file_versions", level = "info", skip_all)]
    pub fn load(
        store: &SessionStore,
        request: &FilesVariantsRequest,
    ) -> Result<(VariantSummary, SourceDiff), Error> {
        if request.left == request.right {
            return Err(Error::invalid("Choose two different review sessions."));
        }
        let read = |id: &SessionId| Self::source(store, id, &request.path, request.side);
        let (left, before) = read(&request.left)?;
        let (right, after) = read(&request.right)?;
        let hunks =
            FileHunkSummary::aligned(before.as_bytes(), after.as_bytes(), request.options.eol)?;
        let mut diff = SourceDiff::from_hunks(
            &before,
            &after,
            &hunks.added_lines,
            &hunks.deletions,
            left.mode.is_some(),
        );
        let options = request.options;
        if options.syntax {
            diff.highlight(
                &request.path,
                left.mode.map(|_| before.as_str()),
                right.mode.map(|_| after.as_str()),
            );
        }
        if options.inline || options.split {
            diff.mark_inline_edits();
        }
        let summary = VariantSummary {
            path: request.path.clone(),
            side: request.side,
            left,
            right,
            added_line_count: hunks.added_lines.iter().map(LineRange::line_count).sum(),
            deleted_line_count: hunks.deletions.iter().map(|d| d.deleted_line_count).sum(),
            change_count: diff.changes.len(),
            aligned_crlf_lines: diff.aligned_crlf_lines,
            eol: options.eol,
        };
        Ok((summary, diff))
    }

    fn source(
        store: &SessionStore,
        id: &SessionId,
        path: &RepoRelativePath,
        side: DiffSide,
    ) -> Result<(VariantSource, String), Error> {
        let session = store.load_session(id)?;
        let (reader, file) = FilesListOperation::change(&session, path)?;
        let (commit, actual_path) = match side {
            DiffSide::Head => (&session.comparison.head, path),
            DiffSide::Base => (
                &session.comparison.merge_base,
                file.old_path.as_ref().unwrap_or(path),
            ),
        };
        let mode = file.mode(side);
        let blob_id = file.blob_id(side).cloned();
        let text = if let Some(expected) = &blob_id {
            let Some((actual, text)) =
                reader.pinned_text(commit, actual_path, FilesPreviewOperation::MAX_BYTES)?
            else {
                return Err(Error::missing("pinned file", actual_path));
            };
            if actual != *expected {
                return Err(Error::invalid(
                    "Pinned object does not match the compared file.",
                ));
            }
            text
        } else {
            String::new()
        };
        let line_count = text.lines().count();
        if line_count > FilesPreviewOperation::MAX_LINES {
            return Err(Error::invalid(
                "file exceeds the 100,000 line comparison limit",
            ));
        }
        Ok((
            VariantSource {
                session_id: id.clone(),
                session_revision: session.revision,
                comparison: session.comparison,
                path: actual_path.clone(),
                mode,
                blob_id,
                line_count,
            },
            text,
        ))
    }
}
