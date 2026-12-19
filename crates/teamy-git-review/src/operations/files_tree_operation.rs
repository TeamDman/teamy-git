use super::FileTree;
use super::FilesListOperation;
use super::FilesListRequest;
use super::FilesTreeReport;
use super::FilesTreeRequest;
use super::OperationError;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct FilesTreeOperation;

impl FilesTreeOperation {
    /// Show the visible tree or expand it temporarily to inspect all matches.
    /// # Errors
    /// Returns invalid limits, session or view read failures, or pinned object errors.
    pub fn execute(
        store: &SessionStore,
        request: FilesTreeRequest,
    ) -> Result<FilesTreeReport, OperationError> {
        if !(1..=1000).contains(&request.limit) {
            return Err(OperationError::invalid("Choose a limit from 1 to 1000."));
        }
        let view = store.load_view(&request.session_id, &request.view_id)?;
        let list = FilesListOperation::filtered(
            store,
            FilesListRequest {
                session_id: request.session_id,
            },
            &request.filter,
        )?;
        let expanded =
            (!request.all && request.filter.is_empty()).then_some(view.expanded_dirs.as_slice());
        let visible = FileTree::new(&list.files).visible(expanded);
        Ok(FilesTreeReport {
            session_id: list.session_id,
            session_revision: list.session_revision,
            comparison: list.comparison,
            view_id: view.view_id,
            view_revision: view.revision,
            filter: request.filter,
            file_count: list.files.len(),
            visible_rows: visible.len(),
            offset: request.offset,
            rows: visible
                .into_iter()
                .skip(request.offset)
                .take(request.limit)
                .collect(),
            provenance: list.provenance,
        })
    }
}
