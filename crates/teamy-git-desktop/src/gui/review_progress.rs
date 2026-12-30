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
        let selected = self.current_file().map(|file| file.status);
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

    /// Mark, never toggle, then move through the current filtered changes.
    pub(super) fn mark_reviewed_and_advance(&mut self) -> Result<(), OperationError> {
        let Some(path) = self.view.selected_file.clone() else {
            return Ok(());
        };
        if self.review_progress().selected.is_none() {
            return Ok(());
        }
        self.mark(
            vec![path],
            ReviewStatus::Reviewed,
            self.session.session_revision,
        )?;
        if self.matching_files.is_empty() {
            return Ok(());
        }
        self.step_file(true, self.view.view_revision)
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

#[test]
fn mark_and_advance_is_not_a_toggle() {
    use super::test_review::source_changes;
    let (_dir, mut state) = source_changes(Some("before"), "after", &["a.md", "b.md"]);
    let a = RepoRelativePath::parse("a.md").unwrap();
    let b = RepoRelativePath::parse("b.md").unwrap();
    state.select_file(a.clone(), None).unwrap();
    state.mark_reviewed_and_advance().unwrap();
    assert!(state.session.reviewed_files.contains(&a));
    assert_eq!(state.view.selected_file.as_ref(), Some(&b));
    state.select_file(a.clone(), None).unwrap();
    state.mark_reviewed_and_advance().unwrap();
    assert!(state.session.reviewed_files.contains(&a));
    assert_eq!(state.view.selected_file.as_ref(), Some(&b));
}
