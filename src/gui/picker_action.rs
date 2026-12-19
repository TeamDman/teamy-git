use super::AttachedReviewSession;
use super::PendingScreen;
use crate::operations::OperationError;
use crate::window_ipc::CheckAction;
use crate::window_ipc::DefinitionAction;
use eframe::egui::Context;

#[derive(Debug)]
pub(super) enum PickerAction {
    Definition(DefinitionAction),
    Checks(CheckAction),
}

impl AttachedReviewSession {
    pub(super) fn handle_picker(
        &mut self,
        ctx: &Context,
        action: PickerAction,
    ) -> Result<Option<PendingScreen>, OperationError> {
        match action {
            PickerAction::Definition(action) => self.definition(ctx, action),
            PickerAction::Checks(action) => self.checks(ctx, action),
        }
    }
}
