use super::AttachedReviewSession;
use super::ExportPreview;
use super::PendingScreen;
use super::ReviewPicker;
use super::Screen;
use crate::operations::DraftExportOperation;
use crate::operations::DraftExportReport;
use crate::operations::DraftExportRequest;
use crate::operations::OperationError as Error;
use crate::store::StoreError;
use crate::window_ipc::ExportAction as Action;
use eframe::egui::Context;

fn invalid(detail: &str) -> Error {
    Error::InvalidInput {
        detail: detail.into(),
    }
}

impl AttachedReviewSession {
    pub(super) fn export(
        &mut self,
        ctx: &Context,
        action: Action,
    ) -> Result<Option<PendingScreen>, Error> {
        let copy = matches!(action, Action::Copy { .. });
        let (expected, include_quotes, include_stale) = match action {
            Action::Dismiss => {
                if matches!(self.picker, Some(ReviewPicker::Export(_))) {
                    self.picker = None;
                }
                return Ok(None);
            }
            Action::Show {
                expected_session_revision,
                include_quotes,
                include_stale,
            } => (expected_session_revision, include_quotes, include_stale),
            Action::Copy {
                expected_session_revision,
                include_quotes,
                include_stale,
            } => (
                Some(expected_session_revision),
                include_quotes,
                include_stale,
            ),
        };
        if self.state.editor.dirty {
            return Err(invalid("Save or discard the draft before exporting."));
        }
        let session = &self.state.session;
        let actual = session.session_revision;
        if let Some(expected) = expected
            && expected != actual
        {
            return Err(StoreError::RevisionConflict {
                entity: "session".into(),
                id: session.session_id.to_string(),
                expected,
                actual,
            }
            .into());
        }
        if self.state.draft_groups.is_empty() {
            return Err(invalid("Save a draft before exporting."));
        }
        if copy
            && !matches!(&self.picker, Some(ReviewPicker::Export(preview))
            if preview.is_current(&self.state) && preview.can_copy(include_quotes, include_stale))
        {
            return Err(invalid(
                "Open a nonempty export preview with the same options before copying.",
            ));
        }
        let store = self.state.store.clone();
        let request = DraftExportRequest {
            session_id: session.session_id.clone(),
            if_revision: Some(actual),
            include_quotes,
            include_stale,
        };
        Ok(Some(PendingScreen::start(
            ctx.clone(),
            "Preparing review…",
            None,
            move || {
                let report = DraftExportOperation::execute(&store, &request)?;
                Ok(Screen::Export(Box::new(report), copy))
            },
        )))
    }

    pub(super) fn finish_export(
        &mut self,
        ctx: &Context,
        report: DraftExportReport,
        copy: bool,
    ) -> Result<(), Error> {
        if copy {
            if let Some(ReviewPicker::Export(preview)) = &mut self.picker
                && preview.is_current(&self.state)
                && preview.copy_verified(ctx, report)
            {
                return Ok(());
            }
        } else {
            let preview = ExportPreview::new(report);
            if preview.is_current(&self.state) {
                self.picker = Some(ReviewPicker::Export(Box::new(preview)));
                return Ok(());
            }
        }
        Err(invalid("The review changed. Reopen the export preview."))
    }
}
