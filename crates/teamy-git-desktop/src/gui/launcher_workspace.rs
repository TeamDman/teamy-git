use super::LauncherAction as Action;
use super::LauncherScreen;
use super::ReviewIcon;
use super::SelectionList;
use super::theme;
use crate::domain::LauncherPicker as Picker;
use eframe::egui::Align;
use eframe::egui::Atom;
use eframe::egui::Button;
use eframe::egui::Key;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;
use eframe::egui::vec2;
use std::path::Path;

impl LauncherScreen {
    pub fn matching_repositories(&self) -> Option<usize> {
        match &self.picker {
            Some((_, SelectionList::Projects(picker))) => Some(picker.count(&self.query)),
            _ => None,
        }
    }

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "Used by legacy standalone launcher rail in launcher_input tests"
        )
    )]
    pub(super) fn workspace_rail(&self, ui: &mut Ui, action: &mut Option<Action>) {
        let compact = theme::compact(ui);
        let roots = &self.form.workspace.roots;
        let search = Button::new((
            "Find repository",
            Atom::grow(),
            theme::secondary("Ctrl+P").size(13.),
        ))
        .min_size(vec2(ui.available_width(), 36.))
        .truncate();
        if ui
            .add(search)
            .on_hover_text("Search Git checkouts in your workspace or the published index")
            .clicked()
            || ui.is_enabled() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::P))
        {
            *action = Some(Action::Pick(if roots.is_empty() {
                Picker::Projects
            } else {
                Picker::Workspace
            }));
        }
        ui.add_space(if compact { 5. } else { 15. });
        ui.horizontal(|ui| {
            ui.label(theme::title("Workspace", 15.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(Button::new(theme::secondary("+ Add folder")).frame_when_inactive(false))
                    .clicked()
                {
                    #[cfg(windows)]
                    let add = Action::Browse(Picker::WorkspaceFolder);
                    #[cfg(not(windows))]
                    let add = Action::Pick(Picker::WorkspaceFolder);
                    *action = Some(add);
                }
            });
        });
        let palette = theme::palette(ui);
        if let Some(error) = &self.form.workspace_error {
            ui.colored_label(palette.warning_color(), error);
        } else if roots.is_empty() {
            ui.label(theme::secondary("Add folders to search your projects together.").size(14.));
        } else {
            let row = 30.;
            let gap = ui.spacing().item_spacing.y;
            let available = (ui.available_height() - 165.).min(180.);
            let count = ((available + gap) / (row + gap)).floor().clamp(1., 5.);
            let height = count * (row + gap) - gap;
            ScrollArea::vertical()
                .id_salt("workspace-roots")
                .max_height(height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for root in roots {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().button_padding.y = 4.;
                            ReviewIcon::Folder.inline(ui, 16., palette.muted_color());
                            let name = Path::new(root)
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or(root);
                            let width = (ui.available_width() - 40.).max(36.);
                            let button = Button::new((name, Atom::grow()))
                                .frame_when_inactive(false)
                                .truncate();
                            if ui
                                .add_sized([width, row], button)
                                .on_hover_text(format!("Browse {root}"))
                                .clicked()
                            {
                                *action = Some(Action::Root(root.clone()));
                            }
                            if ui
                                .add(Button::new(theme::secondary("×")).frame_when_inactive(false))
                                .on_hover_text("Remove from workspace. Files stay on disk.")
                                .clicked()
                            {
                                *action = Some(Action::RemoveRoot(root.clone()));
                            }
                        });
                    }
                });
        }
        ui.add_space(if compact { 4. } else { 12. });
        ui.separator();
        ui.add_space(if compact { 4. } else { 10. });
    }
}
