use super::ReviewWindowState;
use super::source_rows::SourceRows;
use crate::domain::DiffUpdate;
use crate::domain::Revision;
use crate::domain::SourceTarget;
use crate::operations::OperationError;
use crate::operations::ViewDiffOperation;
use crate::operations::ViewDiffRequest;

impl ReviewWindowState {
    pub(super) fn reset_source_rows(&mut self) {
        self.source_rows = self
            .document
            .as_ref()
            .and_then(|doc| doc.source_diff.as_ref())
            .map_or_else(SourceRows::default, |diff| {
                SourceRows::build(diff, self.view.diff)
            });
        if let Some(row) = self.navigator.row {
            self.source_rows.reveal(row);
        }
    }

    pub(super) fn set_diff(
        &mut self,
        update: DiffUpdate,
        expected_revision: Revision,
    ) -> Result<(), OperationError> {
        let old = self.view.diff;
        let view = ViewDiffOperation::execute(
            &self.store,
            &ViewDiffRequest {
                session_id: self.session.session_id.clone(),
                view_id: self.view.view_id.clone(),
                expected_revision,
                update,
            },
        )?;
        self.apply_view(view)?;
        if old == self.view.diff && update.context.is_some() {
            self.reset_source_rows();
            self.navigator.recenter();
        }
        Ok(())
    }

    pub(super) fn expand_diff(&mut self, head_line: usize) -> Result<(), OperationError> {
        let diff = self
            .document
            .as_ref()
            .and_then(|doc| doc.source_diff.as_ref())
            .ok_or_else(|| OperationError::InvalidInput {
                detail: "Open a source diff before expanding context.".into(),
            })?;
        let row = diff
            .resolve(SourceTarget::Head(head_line), None)
            .map_err(|e| OperationError::InvalidInput {
                detail: e.to_string(),
            })?;
        if self.source_rows.expand_at(row) {
            Ok(())
        } else {
            Err(OperationError::InvalidInput {
                detail: format!("Head line {head_line} is already visible."),
            })
        }
    }
}
