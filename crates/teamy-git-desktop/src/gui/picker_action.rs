use super::AttachedReviewSession;
use super::PendingScreen;
use crate::domain::ClassSelection;
use crate::domain::Revision;
use crate::operations::OperationError;
use crate::window_ipc::BrowseAction;
use crate::window_ipc::CheckAction;
use crate::window_ipc::DefinitionAction;
use crate::window_ipc::ExportAction;
use crate::window_ipc::LinkAction;
use crate::window_ipc::MethodAction;
use crate::window_ipc::PreviewAction;
use crate::window_ipc::SearchAction;
use eframe::egui::Context;

#[derive(Debug)]
pub(super) enum PickerAction {
    Definition(DefinitionAction),
    Checks(CheckAction),
    Search(SearchAction),
    Export(ExportAction),
    Links(LinkAction),
    Preview(PreviewAction),
    Browse(BrowseAction),
    Class(ClassSelection, Revision),
    Methods(MethodAction),
}

impl AttachedReviewSession {
    pub(super) fn handle_picker(
        &mut self,
        ctx: &Context,
        action: PickerAction,
    ) -> Result<Option<PendingScreen>, OperationError> {
        match action {
            PickerAction::Class(selection, revision) => {
                if self.picker.is_some() {
                    return Err(OperationError::InvalidInput {
                        detail: "Close the current picker before switching class views.".into(),
                    });
                }
                self.state.class_action(ctx, selection, revision)
            }
            PickerAction::Methods(action) => self.methods(ctx, action),
            PickerAction::Definition(action) => self.definition(ctx, action),
            PickerAction::Browse(action) => self.browse(ctx, action),
            PickerAction::Preview(action) => self.preview(ctx, action),
            PickerAction::Export(action) => self.export(ctx, action),
            PickerAction::Links(action) => self.links(ctx, action),
            PickerAction::Search(action) => self.search(ctx, action),
            PickerAction::Checks(action) => self.checks(ctx, action),
        }
    }
}
