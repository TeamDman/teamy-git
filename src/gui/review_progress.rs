use super::ReviewWindowState;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::Revision;
use crate::operations::OperationError;
use crate::operations::SessionMarkOperation;
use crate::operations::SessionMarkRequest;
use crate::window_ipc::ReviewProgress;

impl ReviewWindowState {
    pub(super) fn review_progress(&self) -> ReviewProgress {
        let selected = self
            .view
            .selected_file
            .as_ref()
            .and_then(|path| self.files.binary_search_by(|file| file.path.cmp(path)).ok())
            .map(|index| self.files[index].status);
        ReviewProgress {
            file_count: self.files.len(),
            reviewed_count: self.session.reviewed_files.len(),
            selected,
        }
    }

    pub(super) fn toggle_reviewed(&mut self) -> Result<(), OperationError> {
        let Some(path) = self.view.selected_file.clone() else {
            return Ok(());
        };
        let Some(status) = self.review_progress().selected else {
            return Ok(());
        };
        self.mark(vec![path], status.toggled(), self.session.session_revision)
    }

    pub(super) fn mark(
        &mut self,
        paths: Vec<RepoRelativePath>,
        status: ReviewStatus,
        expected_revision: Revision,
    ) -> Result<(), OperationError> {
        if self.editor.dirty {
            return Err(OperationError::InvalidInput {
                detail: "Save or discard the edited draft before updating review progress.".into(),
            });
        }
        let report = SessionMarkOperation::mark_listed(
            &self.store,
            SessionMarkRequest {
                session_id: self.session.session_id.clone(),
                paths,
                status,
                expected_revision,
            },
            &self.session,
            &self.files,
        )?;
        if report.session_revision != self.session.session_revision {
            self.refresh_session()?;
        }
        Ok(())
    }
}
