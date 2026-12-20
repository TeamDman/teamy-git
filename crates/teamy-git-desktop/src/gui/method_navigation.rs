use super::AttachedReviewSession;
use super::MethodPicker;
use super::PendingScreen;
use super::ReviewPicker;
use super::ReviewWindowState;
use crate::domain::ClassDisplay;
use crate::domain::ClassSelection;
use crate::domain::MethodKey;
use crate::operations::OperationError;
use crate::window_ipc::MethodAction as Action;
use crate::window_ipc::MethodPickerSnapshot;
use eframe::egui::Context;

impl ReviewWindowState {
    pub(super) fn class_display(&self) -> Option<&ClassDisplay> {
        self.document.as_ref()?.class.as_deref()
    }
}

impl ReviewPicker {
    pub fn method_snapshot(&self, state: &ReviewWindowState) -> Option<Box<MethodPickerSnapshot>> {
        let Self::Methods(picker) = self else {
            return None;
        };
        Some(Box::new(picker.snapshot(state.class_display()?)))
    }
}

impl AttachedReviewSession {
    pub(super) fn methods(
        &mut self,
        ctx: &Context,
        action: Action,
    ) -> Result<Option<PendingScreen>, OperationError> {
        let invalid = |text: &str| OperationError::InvalidInput {
            detail: text.into(),
        };
        if matches!(action, Action::Dismiss) {
            if matches!(self.picker, Some(ReviewPicker::Methods(_))) {
                self.picker = None;
            }
            return Ok(None);
        }
        let class = self
            .state
            .class_display()
            .ok_or_else(|| invalid("Select a changed class in a JAR review."))?;
        if class.methods.is_empty() {
            return Err(invalid(
                "No changed methods were identified. Inspect the class listing or raw bytes.",
            ));
        }
        if let Action::Open { query } = action {
            if query.chars().count() > MethodPicker::LIMIT || query.chars().any(char::is_control) {
                return Err(invalid(
                    "Use up to 256 characters on one line to find a method.",
                ));
            }
            if !matches!(self.picker, None | Some(ReviewPicker::Methods(_))) {
                return Err(invalid(
                    "Close the current picker before choosing a method.",
                ));
            }
            self.picker = Some(ReviewPicker::Methods(MethodPicker::new(class, query)));
            return Ok(None);
        }
        let Some(ReviewPicker::Methods(picker)) = &self.picker else {
            return Err(invalid(
                "Open the changed methods picker before choosing a method.",
            ));
        };
        let (method, revision) = match action {
            Action::Pick {
                number,
                expected_view_revision,
            } => {
                let selected = picker.visible_method(class, number).ok_or_else(|| {
                    invalid("Choose a method number visible in the current results.")
                })?;
                (
                    Some(MethodKey {
                        name: selected.name.clone(),
                        descriptor: selected.descriptor.clone(),
                    }),
                    expected_view_revision,
                )
            }
            Action::All {
                expected_view_revision,
            } => (None, expected_view_revision),
            Action::Open { .. } | Action::Dismiss => {
                unreachable!("non-selection actions handled above")
            }
        };
        let selection = ClassSelection {
            view: MethodPicker::target(class),
            method,
        };
        let task = self.state.class_action(ctx, selection, revision)?;
        self.picker = None;
        Ok(task)
    }
}
