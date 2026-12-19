use super::AttachedReviewSession;
use super::CheckPicker;
use super::PendingScreen;
use super::ReviewPicker;
use super::Screen;
use crate::domain::DiffSide;
use crate::domain::FileFilter;
use crate::domain::SourceTarget;
use crate::operations::CheckFocus;
use crate::operations::FilesChecksOperation;
use crate::operations::FilesChecksReport;
use crate::operations::OperationError;
use crate::window_ipc::CheckAction as Action;
use eframe::egui::Context;
use tokio::task;

impl AttachedReviewSession {
    pub(super) fn checks(
        &mut self,
        ctx: &Context,
        action: Action,
    ) -> Result<Option<PendingScreen>, OperationError> {
        match action {
            Action::Dismiss => {
                if matches!(self.picker, Some(ReviewPicker::Checks(_))) {
                    self.picker = None;
                }
                Ok(None)
            }
            Action::Pick {
                number,
                expected_view_revision,
            } => {
                let picker = self
                    .picker
                    .as_ref()
                    .and_then(ReviewPicker::checks)
                    .ok_or_else(|| OperationError::InvalidInput {
                        detail: "Open review checks before choosing a result.".into(),
                    })?;
                self.validate_checks(&picker.report)?;
                let hit =
                    picker
                        .visible_check(number)
                        .ok_or_else(|| OperationError::InvalidInput {
                            detail: format!("No visible check at result {number}."),
                        })?;
                let target = match hit.side {
                    DiffSide::Head => SourceTarget::Head(hit.line),
                    DiffSide::Base => SourceTarget::Base(hit.line),
                };
                self.state
                    .visit_source(hit.path.clone(), target, expected_view_revision)?;
                self.picker = None;
                Ok(None)
            }
            Action::Open {
                current_file,
                include_new_throws,
                topic,
                focus,
            } => {
                if topic.is_some() && focus.is_some() {
                    return Err(OperationError::InvalidInput {
                        detail: "Choose a topic or ask for a suggestion.".into(),
                    });
                }
                let (path, filter) = if current_file {
                    let selected = self.state.view.selected_file.clone().ok_or_else(|| {
                        OperationError::InvalidInput {
                            detail: "Select a file to check.".into(),
                        }
                    })?;
                    (Some(selected), FileFilter::default())
                } else {
                    (None, self.state.file_filter.clone())
                };
                let store = self.state.store.clone();
                let eol = self.state.view.diff.eol;
                let session = self.state.session.session_id.clone();
                let label = if focus.is_some() {
                    "Checking changes and matching your focus locally…"
                } else {
                    "Checking changed lines…"
                };
                Ok(Some(PendingScreen::start_async(
                    ctx.clone(),
                    label,
                    None,
                    async move {
                        let mut report = task::spawn_blocking(move || {
                            FilesChecksOperation::aligned(
                                &store,
                                session,
                                filter,
                                path,
                                include_new_throws,
                                eol,
                            )
                        })
                        .await??;
                        if let Some(goal) = &focus {
                            report.focus = Some(CheckFocus::suggest(goal).await?);
                        }
                        Ok(Screen::Checks(Box::new(CheckPicker::new(
                            report,
                            topic,
                            focus.unwrap_or_default(),
                        ))))
                    },
                )))
            }
        }
    }

    pub(super) fn finish_checks(&mut self, picker: CheckPicker) -> Result<(), OperationError> {
        self.validate_checks(&picker.report)?;
        self.picker = Some(ReviewPicker::Checks(picker));
        Ok(())
    }

    fn validate_checks(&self, report: &FilesChecksReport) -> Result<(), OperationError> {
        if report.session_id != self.state.session.session_id
            || report.comparison != self.state.session.comparison
            || report.eol != self.state.view.diff.eol
            || (report.path.is_none() && report.filter != self.state.file_filter)
            || report
                .path
                .as_ref()
                .is_some_and(|path| self.state.view.selected_file.as_ref() != Some(path))
            || (report.filter.status.is_some()
                && report.session_revision != self.state.session.session_revision)
        {
            return Err(OperationError::InvalidInput {
                detail: "The comparison or filters changed. Run checks again.".into(),
            });
        }
        Ok(())
    }
}
