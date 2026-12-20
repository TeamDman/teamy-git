use super::LauncherAction as Action;
use super::LauncherScreen;
use super::SelectionList;
use super::theme;
use crate::domain::LauncherMode;
use eframe::egui::Key;
use eframe::egui::Ui;

impl LauncherScreen {
    pub(super) fn choices(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        let Some((target, list)) = &mut self.picker else {
            return;
        };
        if let SelectionList::Revisions(picker) = list {
            if let Some(request) = picker.show(ui, *target, &self.form) {
                *action = Some(Action::Revisions(request));
            }
            return;
        }
        if let SelectionList::Folders(picker) = list {
            if let Some(request) = picker.show(ui, *target) {
                *action = Some(Action::Choices(request));
            }
            return;
        }
        if let SelectionList::Pulls(picker) = list {
            if let Some(request) = picker.show(ui) {
                *action = Some(Action::Choices(request));
            }
            return;
        }
        let label = match list {
            SelectionList::Pairs(_) if self.form.mode == LauncherMode::Jars => "Match JAR builds",
            SelectionList::Pairs(_) if self.form.tag_prefixes().is_some() => "Match release tags",
            SelectionList::Pairs(_) => "Match subfolders",
            SelectionList::Projects(_) => "Find a repository",
            SelectionList::Folders(_) | SelectionList::Revisions(_) | SelectionList::Pulls(_) => {
                return;
            }
        };
        if ui
            .button("←   Back")
            .on_hover_text("Back to new review   Esc")
            .clicked()
            || ui.input(|i| i.key_pressed(Key::Escape))
        {
            self.picker = None;
            return;
        }
        ui.add_space(10.);
        ui.label(theme::title(label, 26.));
        ui.add_space(12.);
        let selection = match list {
            SelectionList::Pairs(picker) => {
                if let Some(selection) = picker.show(ui, &mut self.query) {
                    if let Err(error) = self.form.accept_pairs(&picker.report, selection) {
                        self.form.form_error = Some(error.to_string());
                    }
                    self.picker = None;
                }
                return;
            }
            SelectionList::Projects(picker) => picker.show(
                ui,
                &mut self.query,
                !self.form.workspace.roots.is_empty(),
                action,
            ),
            SelectionList::Folders(_) | SelectionList::Revisions(_) | SelectionList::Pulls(_) => {
                return;
            }
        };
        if let Some(value) = selection {
            let target = *target;
            self.accept(target, value);
        }
    }
}
