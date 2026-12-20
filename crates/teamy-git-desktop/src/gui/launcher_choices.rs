use super::LauncherAction as Action;
use super::LauncherScreen;
use super::SelectionList;
use super::theme;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker;
use crate::operations::RepoBrowseReport;
use eframe::egui::Atom;
use eframe::egui::Button;
use eframe::egui::Key;
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::vec2;
use std::path::Path;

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
        let label = match target {
            LauncherPicker::Pairs if self.form.mode == LauncherMode::Jars => "Match JAR builds",
            LauncherPicker::Pairs if self.form.tag_prefixes().is_some() => "Match release tags",
            LauncherPicker::Pairs => "Match subfolders",
            LauncherPicker::Pulls => "Choose a pull request",
            LauncherPicker::WorkspaceFolder => "Add a workspace folder",
            LauncherPicker::Workspace | LauncherPicker::Projects => "Find a repository",
            LauncherPicker::Repository => "Choose a repository",
            LauncherPicker::BaseFolder => "Choose the base folder",
            LauncherPicker::HeadFolder => "Choose the head folder",
            LauncherPicker::BaseJar => "Choose the base JAR",
            LauncherPicker::HeadJar => "Choose the head JAR",
            LauncherPicker::BaseRevision => "Choose the base revision",
            LauncherPicker::HeadRevision => "Choose the head revision",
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
        ui.horizontal(|ui| {
            ui.label(theme::title(label, 26.));
            if let SelectionList::Folders(folders) = list {
                theme::path_tail(ui, &folders.path, 2);
            }
        });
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
            SelectionList::Pulls(picker) => picker.show(ui, &mut self.query, action),
            SelectionList::Projects(picker) => picker.show(
                ui,
                &mut self.query,
                !self.form.workspace.roots.is_empty(),
                action,
            ),
            SelectionList::Folders(data) => {
                Self::folder_choices(ui, data, &mut self.query, &mut self.location, action)
            }
            SelectionList::Revisions(_) => return,
        };
        if let Some(value) = selection {
            let target = *target;
            if target == LauncherPicker::WorkspaceFolder {
                *action = Some(Action::AddRoot(value));
            } else {
                self.accept(target, value);
            }
        }
    }

    fn folder_choices(
        ui: &mut Ui,
        data: &RepoBrowseReport,
        query: &mut String,
        location: &mut String,
        action: &mut Option<Action>,
    ) -> Option<String> {
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    data.parent.is_some(),
                    Button::new("Up").min_size(vec2(44., 36.)),
                )
                .clicked()
                && let Some(parent) = &data.parent
            {
                *action = Some(Action::Browse(parent.clone()));
            }
            let width = (ui.available_width() - 58.).max(100.);
            let edit = ui.add_sized(
                [width, 36.],
                TextEdit::singleline(location)
                    .margin(8)
                    .hint_text("Folder path"),
            );
            if ui.add(Button::new("Go").min_size(vec2(46., 36.))).clicked()
                || edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
            {
                *action = Some(Action::Browse(location.clone()));
            }
        });
        ui.horizontal(|ui| {
            let jars = data.jars.is_some();
            let width = (ui.available_width() - if jars { 0. } else { 158. }).max(100.);
            ui.add_sized(
                [width, 38.],
                TextEdit::singleline(query).margin(8).hint_text(if jars {
                    "Filter JARs and folders"
                } else {
                    "Filter folders"
                }),
            );
            !jars
                && theme::primary(ui, "Use this folder", *location == data.path)
                    .on_disabled_hover_text("Press Go to load the new path")
                    .clicked()
        })
        .inner
        .then(|| data.path.clone())
        .or_else(|| Self::browse_rows(ui, data, query, action))
    }

    fn browse_rows(
        ui: &mut Ui,
        data: &RepoBrowseReport,
        query: &str,
        action: &mut Option<Action>,
    ) -> Option<String> {
        ui.add_space(8.);
        let filter = query.to_lowercase();
        let jars = data.jars.iter().flatten().map(|name| (name, "JAR", true));
        let folders = data.folders.iter().map(|entry| {
            (
                &entry.name,
                if entry.git_marker {
                    "Git     ›"
                } else {
                    "›"
                },
                false,
            )
        });
        let matches: Vec<_> = jars
            .chain(folders)
            .filter(|(name, _, _)| name.to_lowercase().contains(&filter))
            .collect();
        if matches.is_empty() {
            ui.label(theme::secondary(
                match (data.jars.is_some(), filter.is_empty()) {
                    (true, true) => "No JARs or subfolders",
                    (true, false) => "No matching JARs or folders",
                    (false, true) => "No subfolders",
                    (false, false) => "No matching folders",
                },
            ));
        }
        let height = (ui.clip_rect().bottom() - ui.cursor().top() - 16.).max(140.);
        let mut selected = None;
        ScrollArea::vertical()
            .id_salt((&data.path, data.jars.is_some()))
            .max_height(height)
            .auto_shrink([false, true])
            .show_rows(ui, 34., matches.len(), |ui, rows| {
                for i in rows {
                    let (name, hint, jar) = matches[i];
                    let button = Button::new((
                        RichText::new(name).color(theme::TEXT).size(15.),
                        Atom::grow(),
                        RichText::new(hint).color(theme::ACCENT),
                    ))
                    .truncate()
                    .min_size(vec2(ui.available_width(), 34.))
                    .frame_when_inactive(false);
                    if ui.add(button).on_hover_text(name).clicked() {
                        let path = Path::new(&data.path).join(name).display().to_string();
                        if jar {
                            selected = Some(path);
                        } else {
                            *action = Some(Action::Browse(path));
                        }
                    }
                }
            });
        selected
    }
}
