use super::FilesDiffOperation;
use super::FilesListOperation;
use super::FilesPreviewOperation;
use super::FilesVariantsReport;
use super::FilesVariantsRequest;
use super::LoadedVariants;
use super::OperationError as Error;
use super::VariantSource;
use super::VariantSummary;
use super::jar_evidence::ClassListing;
use crate::document::SourceDiff;
use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::git_review::FileHunkSummary;
use crate::store::SessionStore;
use teamy_git_jar::MAX_ENTRY_BYTES;

enum VersionContent {
    Text(String),
    Class(Option<Vec<u8>>),
}

#[derive(Debug)]
pub struct FilesVariantsOperation;

impl FilesVariantsOperation {
    /// Compare the same side of two changes. Unified 'base' numbers refer to
    /// the left session. 'head' numbers always refer to the right session.
    /// # Errors
    /// Fails if either pin, path or requested representation is unavailable.
    pub fn execute(
        store: &SessionStore,
        request: &FilesVariantsRequest,
    ) -> Result<FilesVariantsReport, Error> {
        let LoadedVariants {
            summary,
            diff: source,
            class,
        } = Self::load(store, request)?;
        let (lines, split_rows) = source.into_rows(request.options.context, request.options.split);
        Ok(FilesVariantsReport {
            same_entry: summary.same_entry(),
            summary,
            class,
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
    ) -> Result<LoadedVariants, Error> {
        if request.left == request.right {
            return Err(Error::invalid("Choose two different review sessions."));
        }
        let read = |id: &SessionId| Self::source(store, id, &request.path, request.side);
        let (mut left, before) = read(&request.left)?;
        let (mut right, after) = read(&request.right)?;
        let options = request.options;
        let (mut diff, jar, class) = match (before, after) {
            (VersionContent::Class(a), VersionContent::Class(b)) => {
                let selection = request.class.clone().unwrap_or_default();
                let listing = ClassListing::render(a.as_deref(), b.as_deref(), &selection)?;
                left.line_count = listing.base.lines().count();
                right.line_count = listing.head.lines().count();
                let diff = FilesDiffOperation::generated_diff(&listing.base, &listing.head)?;
                (diff, Some(listing.change), Some(listing.display))
            }
            (VersionContent::Text(a), VersionContent::Text(b)) => {
                if request.class.is_some() {
                    return Err(Error::invalid("Choose a .class entry in two JAR reviews."));
                }
                let hunks = FileHunkSummary::aligned(a.as_bytes(), b.as_bytes(), options.eol)?;
                let mut diff = SourceDiff::from_hunks(
                    &a,
                    &b,
                    &hunks.added_lines,
                    &hunks.deletions,
                    left.mode.is_some(),
                );
                if options.syntax {
                    diff.highlight(
                        &request.path,
                        left.mode.map(|_| a.as_str()),
                        right.mode.map(|_| b.as_str()),
                    );
                }
                (diff, None, None)
            }
            _ => {
                return Err(Error::invalid(
                    "Choose two JAR reviews to compare class files.",
                ));
            }
        };
        if options.inline || options.split {
            diff.mark_inline_edits();
        }
        let summary = VariantSummary {
            path: request.path.clone(),
            side: request.side,
            left,
            right,
            added_line_count: diff.added_line_count,
            deleted_line_count: diff.deleted_line_count,
            change_count: diff.changes.len(),
            aligned_crlf_lines: diff.aligned_crlf_lines,
            eol: options.eol,
            jar,
        };
        Ok(LoadedVariants {
            summary,
            diff,
            class,
        })
    }

    fn source(
        store: &SessionStore,
        id: &SessionId,
        path: &RepoRelativePath,
        side: DiffSide,
    ) -> Result<(VariantSource, VersionContent), Error> {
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
        let class = reader.is_class(actual_path);
        if let Some(expected) = &blob_id {
            let Some((actual, byte_len)) = reader.pinned_blob(commit, actual_path)? else {
                return Err(Error::missing("pinned file", actual_path));
            };
            if actual != *expected {
                return Err(Error::invalid(
                    "Pinned object does not match the compared file.",
                ));
            }
            let limit = if class {
                MAX_ENTRY_BYTES as u64
            } else {
                FilesPreviewOperation::MAX_BYTES
            };
            if byte_len > limit {
                return Err(Error::invalid(format!(
                    "file exceeds the {limit} byte preview limit"
                )));
            }
        }
        let (payload, line_count) = if class {
            let bytes = blob_id
                .as_ref()
                .map(|id| reader.read_blob_bytes(id))
                .transpose()?;
            (VersionContent::Class(bytes), 0)
        } else {
            let text = blob_id
                .as_ref()
                .map(|id| reader.read_text(id))
                .transpose()?
                .unwrap_or_default();
            let line_count = text.lines().count();
            if line_count > FilesPreviewOperation::MAX_LINES {
                return Err(Error::invalid(
                    "file exceeds the 100,000 line comparison limit",
                ));
            }
            (VersionContent::Text(text), line_count)
        };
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
            payload,
        ))
    }
}
