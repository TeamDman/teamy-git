use super::AttachedReviewSession;
use super::ReviewWindowState;
use super::UiAction;
use super::keybinding::hint;
use crate::domain::RepoRelativePath;
use crate::operations::ReviewFilePath;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::RichText;
use eframe::egui::Ui;

impl ReviewWindowState {
    pub(super) fn path_details(&self, path: &RepoRelativePath) -> Option<ReviewFilePath> {
        let index = self
            .files
            .binary_search_by(|file| file.path.cmp(path))
            .ok()?;
        ReviewFilePath::from_entry(&self.session.source, &self.files[index].entry()).ok()
    }
}

impl AttachedReviewSession {
    pub(super) fn copy_review_path(&self, action: UiAction, notice: &mut Option<String>) {
        if let Some(path) = &self.state.view.selected_file {
            self.copy_path_for(path, action, notice);
        } else {
            *notice = Some("Open a file first".into());
        }
    }

    fn copy_path_for(
        &self,
        path: &RepoRelativePath,
        action: UiAction,
        notice: &mut Option<String>,
    ) {
        let Some(mut details) = self.state.path_details(path) else {
            *notice = Some("This file is no longer part of the comparison".into());
            return;
        };
        let side = details.side_label();
        if action == UiAction::CopyRelativePath {
            self.ctx.copy_text(details.relative_path.to_string());
            *notice = Some(format!("Copied relative path · {side}"));
        } else {
            details.check_current_location();
            if let Some(absolute) = details.absolute_path {
                self.ctx.copy_text(absolute);
                *notice = Some(format!("Copied full path · {side}"));
            } else {
                *notice = details.unavailable_reason;
            }
        }
    }
}

/// The shared header's fixed title and right-hand actions share one unwrapped line.
/// Use its action slot for a single wrapping title-and-buttons row, keeping the
/// shell's parent navigation, subtitle, icon and theme.
pub(super) fn file_title(
    ui: &mut Ui,
    review: Option<&AttachedReviewSession>,
    path: &RepoRelativePath,
    notice: &mut Option<String>,
) {
    ui.with_layout(
        Layout::left_to_right(Align::Center).with_main_wrap(true),
        |ui| {
            ui.add(
                Label::new(
                    RichText::new(path.file_name())
                        .heading()
                        .strong()
                        .size(22.0),
                )
                .wrap(),
            );
            let Some(review) = review else {
                return;
            };
            let Some(details) = review.state.path_details(path) else {
                return;
            };
            ui.weak(details.side_label());
            let full = details.absolute_path.as_deref();
            let reason = details
                .unavailable_reason
                .as_deref()
                .unwrap_or("No working file");
            if ui
                .add_enabled(full.is_some(), Button::new("Copy full path"))
                .on_hover_text(hint(ui, UiAction::CopyFullPath, full.unwrap_or_default()))
                .on_disabled_hover_text(reason)
                .clicked()
            {
                review.copy_path_for(path, UiAction::CopyFullPath, notice);
            }
            if ui
                .button("Copy relative path")
                .on_hover_text(hint(
                    ui,
                    UiAction::CopyRelativePath,
                    details.relative_path.as_str(),
                ))
                .clicked()
            {
                review.copy_path_for(path, UiAction::CopyRelativePath, notice);
            }
        },
    );
}
