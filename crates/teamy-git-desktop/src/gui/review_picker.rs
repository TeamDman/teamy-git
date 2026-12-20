use super::CheckPicker;
use super::DefinitionPicker;
use super::ExportPreview;
use super::LinkPicker;
use super::MethodPicker;
use super::PickerAction;
use super::ReferenceViewer;
use super::ReviewWindowState;
use super::SearchPicker;
use super::TreeBrowser;
use crate::window_ipc::ExportSnapshot;
use crate::window_ipc::MethodAction;
use crate::window_ipc::PreviewSnapshot;
use eframe::egui::Context;

#[derive(Debug)]
pub(super) enum ReviewPicker {
    Definitions(DefinitionPicker),
    Checks(CheckPicker),
    Methods(MethodPicker),
    Search(Box<SearchPicker>),
    Links(Box<LinkPicker>),
    Export(Box<ExportPreview>),
    Preview(Box<ReferenceViewer>),
    Browse(Box<TreeBrowser>),
}

impl ReviewPicker {
    pub fn export_snapshot(&self) -> Option<ExportSnapshot> {
        match self {
            Self::Export(preview) => Some(preview.snapshot()),
            _ => None,
        }
    }

    pub fn preview_snapshot(&self) -> Option<PreviewSnapshot> {
        if let Self::Preview(viewer) = self {
            Some(viewer.snapshot())
        } else {
            None
        }
    }

    pub fn definitions(&self) -> Option<&DefinitionPicker> {
        if let Self::Definitions(picker) = self {
            Some(picker)
        } else {
            None
        }
    }

    pub fn search(&self) -> Option<&SearchPicker> {
        if let Self::Search(picker) = self {
            Some(picker)
        } else {
            None
        }
    }

    pub fn checks(&self) -> Option<&CheckPicker> {
        if let Self::Checks(picker) = self {
            Some(picker)
        } else {
            None
        }
    }

    pub fn set_error(&mut self, message: String) {
        match self {
            Self::Definitions(picker) => picker.error = Some(message),
            Self::Export(preview) => preview.error = Some(message),
            Self::Links(picker) => picker.error = Some(message),
            Self::Browse(picker) => picker.error = Some(message),
            Self::Preview(picker) => picker.error = Some(message),
            Self::Search(picker) => picker.error = Some(message),
            Self::Checks(picker) => picker.error = Some(message),
            Self::Methods(picker) => picker.error = Some(message),
        }
    }

    pub fn show(&mut self, ctx: &Context, state: &ReviewWindowState) -> Option<PickerAction> {
        let revision = state.view.view_revision;
        match self {
            Self::Definitions(picker) => picker
                .show(
                    ctx,
                    revision,
                    state.call_site(picker.side),
                    !state.session.source.changed_paths_only(),
                    state.current_file(),
                )
                .map(PickerAction::Definition),
            Self::Export(preview) => preview.show(ctx).map(PickerAction::Export),
            Self::Links(picker) => picker.show(ctx, state).map(PickerAction::Links),
            Self::Preview(picker) => picker.show(ctx),
            Self::Browse(picker) => picker.show(ctx, state).map(PickerAction::Browse),
            Self::Search(picker) => picker
                .show(
                    ctx,
                    revision,
                    state.matching_files.len(),
                    state.view.diff.eol,
                    state.jar_counts.is_some(),
                )
                .map(PickerAction::Search),
            Self::Checks(picker) => picker.show(ctx, revision).map(PickerAction::Checks),
            Self::Methods(picker) => match state.class_display() {
                Some(class) => picker.show(ctx, class, revision),
                None => Some(MethodAction::Dismiss),
            }
            .map(PickerAction::Methods),
        }
    }
}
