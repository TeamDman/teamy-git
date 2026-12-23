use super::ChangedFileReport;
use super::FilesListReport;
use super::FilesListRequest;
use super::OperationError;
use crate::domain::ChangedFile;
use crate::domain::FileFilter;
use crate::domain::LineRange;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::StateProvenance;
use crate::git_review::GitReviewReader;
use crate::git_review::LoadedBlobContent;
use crate::store::SessionStore;
use crate::store::StoredSession;

#[derive(Debug)]
pub struct FilesListOperation;
impl FilesListOperation {
    pub(super) fn changes(
        session: &StoredSession,
    ) -> Result<(GitReviewReader, Vec<ChangedFile>), OperationError> {
        let reader = GitReviewReader::open_source(&session.source)?;
        let files = reader.changed_entries(&session.comparison)?;
        Ok((reader, files))
    }

    pub(super) fn change(
        session: &StoredSession,
        path: &RepoRelativePath,
    ) -> Result<(GitReviewReader, ChangedFile), OperationError> {
        let reader = GitReviewReader::open_source(&session.source)?;
        let file = reader
            .changed_entry(&session.comparison, path)?
            .ok_or_else(|| OperationError::missing("changed file", path))?;
        Ok((reader, file))
    }

    pub(super) fn at_path(
        session: &StoredSession,
        path: Option<&RepoRelativePath>,
    ) -> Result<(GitReviewReader, Vec<ChangedFile>), OperationError> {
        if let Some(path) = path {
            let (reader, file) = Self::change(session, path)?;
            Ok((reader, vec![file]))
        } else {
            Self::changes(session)
        }
    }

    #[tracing::instrument(name = "compare_pinned_trees", level = "info", skip_all)]
    pub(super) fn matching_changes(
        session: &StoredSession,
        filter: &FileFilter,
        path: Option<&RepoRelativePath>,
    ) -> Result<(GitReviewReader, Vec<ChangedFile>), OperationError> {
        let (reader, mut changes) = Self::at_path(session, path)?;
        let matches = filter.predicate();
        changes.retain(|file| {
            let status = ReviewStatus::for_path(&file.path, &session.reviewed_files);
            matches(&file.path, file.old_path.as_ref(), file.change_kind, status)
        });
        Ok((reader, changes))
    }

    /// # Errors
    /// Propagates session, comparison and blob read errors.
    pub fn execute(
        store: &SessionStore,
        request: FilesListRequest,
    ) -> Result<FilesListReport, OperationError> {
        Self::filtered(store, request, &FileFilter::default())
    }

    /// Narrow the path set before reading any blob content for line counts.
    ///
    /// # Errors
    /// Propagates session, comparison and blob read errors.
    #[tracing::instrument(name = "list_changes", level = "info", skip_all)]
    pub fn filtered(
        store: &SessionStore,
        request: FilesListRequest,
        filter: &FileFilter,
    ) -> Result<FilesListReport, OperationError> {
        let session = store.load_session(&request.session_id)?;
        let (reader, changes) = Self::matching_changes(&session, filter, None)?;
        let mut files = Self::summarize(&session, &reader, changes)?;
        let jar_counts = reader.jars().map(|_| {
            files
                .iter()
                .filter_map(|f| f.jar.as_ref().map(|j| j.kind))
                .collect()
        });
        files.retain(|file| filter.matches_jar(file.jar.as_ref()));
        let content_counts = files.iter().collect();
        if let Some(want) = filter.content {
            files.retain(|f| want.matches(f.text_equivalence, f.java_spacing, f.rust_formatting));
        }
        Ok(FilesListReport {
            session_id: request.session_id,
            session_revision: session.revision,
            comparison: session.comparison,
            files,
            content_counts,
            jar_counts,
            provenance: StateProvenance::Saved,
        })
    }

    #[tracing::instrument(name = "summarize_changed_blobs", level = "info", skip_all)]
    pub(super) fn summarize(
        session: &StoredSession,
        reader: &GitReviewReader,
        changes: Vec<ChangedFile>,
    ) -> Result<Vec<ChangedFileReport>, OperationError> {
        Self::map_files(reader, changes, |reader, mut file| {
            let status = ReviewStatus::for_path(&file.path, &session.reviewed_files);
            let content = reader.read_change(&mut file)?;
            let base_anchorable = content.base_anchorable(&file);
            let (text_equivalence, java_spacing) = content.classify(&file, true);
            let rust_formatting = text_equivalence.is_none() && content.rust_formatting(&file);
            let non_anchorable_reason = match content.head {
                LoadedBlobContent::Utf8Text { .. } => None,
                LoadedBlobContent::NonAnchorable { reason, .. } => Some(reason),
            };
            Ok(ChangedFileReport {
                path: file.path,
                old_path: file.old_path,
                change_kind: file.change_kind,
                status,
                base_mode: file.base_mode,
                head_mode: file.head_mode,
                base_blob_id: file.base_blob_id,
                head_blob_id: file.head_blob_id,
                added_line_count: file.added_lines.iter().map(LineRange::line_count).sum(),
                deletion_count: file.deletions.len(),
                deleted_line_count: file.deletions.iter().map(|d| d.deleted_line_count).sum(),
                base_anchorable,
                text_equivalence,
                java_spacing,
                rust_formatting,
                jar: content.jar,
                anchorable: non_anchorable_reason.is_none(),
                non_anchorable_reason,
            })
        })
    }
}
