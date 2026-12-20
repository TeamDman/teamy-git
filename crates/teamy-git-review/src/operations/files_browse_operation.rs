use super::FilesBrowseReport;
use super::FilesBrowseRequest;
use super::OperationError;
use crate::domain::PathQuery;
use crate::domain::StateProvenance;
use crate::git_review::GitReviewReader;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct FilesBrowseOperation;

impl FilesBrowseOperation {
    pub const PAGE_SIZE: usize = 100;

    /// Browse direct children, or search regular files recursively without
    /// opening their blobs. The query never becomes a filesystem path.
    ///
    /// # Errors
    /// Rejects invalid page sizes and unreadable commit or directory trees.
    pub fn execute(
        store: &SessionStore,
        request: FilesBrowseRequest,
    ) -> Result<FilesBrowseReport, OperationError> {
        let FilesBrowseRequest {
            session_id,
            side,
            directory,
            query,
            recursive,
            offset,
            limit,
        } = request;
        if !(1..=1000).contains(&limit) {
            return Err(OperationError::invalid(
                "Browse limit must be between 1 and 1000.",
            ));
        }
        let session = store.load_session(&session_id)?;
        let reader = GitReviewReader::open_source(&session.source)?;
        let filter = PathQuery::new(&query);
        let recursive = recursive || !filter.is_empty();
        let commit = session.comparison.commit(side).clone();
        let result = reader.list_pinned(
            &commit,
            directory.as_ref(),
            filter,
            recursive,
            offset,
            limit,
        )?;
        Ok(FilesBrowseReport {
            session_id,
            session_revision: session.revision,
            head: session.comparison.head,
            side,
            commit,
            changed_paths_only: session.source.changed_paths_only(),
            directory,
            query,
            recursive,
            offset,
            limit,
            match_count: result.count,
            skipped: result.skipped,
            entries: result.entries,
            provenance: StateProvenance::Saved,
        })
    }
}
