use super::LauncherAction as Action;
use super::LauncherScreen;
use super::SelectionList;
use super::theme;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker;
use crate::operations::RepoBrowseReport;
use crate::operations::RepoInspectReport;
use chrono::DateTime;
use eframe::egui::Atom;
use eframe::egui::Button;
use eframe::egui::FontId;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::TextEdit;
use eframe::egui::TextFormat;
use eframe::egui::Ui;
use eframe::egui::text::LayoutJob;
use eframe::egui::vec2;
use std::path::Path;

impl LauncherScreen {
    pub(super) fn choices(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        let Some((target, list)) = &mut self.picker else {
            return;
        };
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
            SelectionList::Revisions(data) => {
                Self::revision_choices(ui, data, &mut self.query, action)
            }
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

    fn revision_choices(
        ui: &mut Ui,
        data: &RepoInspectReport,
        query: &mut String,
        action: &mut Option<Action>,
    ) -> Option<String> {
        let mut choice = None;
        let root = data
            .repo_path
            .strip_prefix(r"\\?\")
            .unwrap_or(&data.repo_path);
        ui.add(Label::new(theme::secondary(root)).truncate());
        ui.add(
            TextEdit::singleline(query)
                .margin(9)
                .desired_width(f32::INFINITY)
                .hint_text("Filter by branch, tag, commit, author or message"),
        );
        ui.add_space(8.);
        let filter = query.to_lowercase();
        let height = (ui.clip_rect().bottom() - ui.cursor().top() - 56.).max(150.);
        let width = ui.available_width();
        if width >= 610. {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(width * 0.34);
                    choice = Self::refs(ui, data, &filter, height);
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    choice =
                        Self::commits_list(ui, data, &filter, height, action).or(choice.take());
                });
            });
        } else {
            choice = Self::refs(ui, data, &filter, height * 0.35);
            ui.add_space(12.);
            choice = Self::commits_list(ui, data, &filter, height * 0.55, action).or(choice);
        }
        choice
    }

    fn refs(ui: &mut Ui, data: &RepoInspectReport, filter: &str, height: f32) -> Option<String> {
        let mut choice = None;
        ui.label(theme::title("Branches and tags", 16.));
        let items: Vec<_> = data
            .references
            .iter()
            .filter(|r| filter.is_empty() || r.to_lowercase().contains(filter))
            .collect();
        if items.is_empty() {
            ui.label(theme::secondary("No matching refs"));
        }
        ScrollArea::vertical()
            .id_salt(("branches", &data.repo_path))
            .max_height(height)
            .auto_shrink([false, true])
            .show_rows(ui, 34., items.len(), |ui, rows| {
                for i in rows {
                    let reference = items[i];
                    let (kind, name) = reference
                        .strip_prefix("refs/")
                        .unwrap_or(reference)
                        .split_once('/')
                        .unwrap_or(("", reference));
                    let label = match kind {
                        "tags" => "Tag",
                        "remotes" => "Remote",
                        "heads" if data.branch.as_deref() == Some(name) => "Current",
                        _ => "",
                    };
                    let button = Button::new((
                        RichText::new(name).color(theme::ACCENT),
                        Atom::grow(),
                        theme::secondary(label).size(12.),
                    ))
                    .truncate()
                    .min_size(vec2(ui.available_width(), 34.))
                    .frame_when_inactive(false);
                    if ui.add(button).on_hover_text(reference).clicked() {
                        choice = Some(reference.clone());
                    }
                }
            });
        choice
    }

    fn commits_list(
        ui: &mut Ui,
        data: &RepoInspectReport,
        filter: &str,
        height: f32,
        action: &mut Option<Action>,
    ) -> Option<String> {
        let mut choice = None;
        ui.label(theme::title("Recent commits", 16.));
        ScrollArea::vertical()
            .id_salt(("history", &data.repo_path))
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let mut count = 0;
                for commit in &data.commits {
                    if !filter.is_empty()
                        && !commit.id.as_str().contains(filter)
                        && !commit.subject.to_lowercase().contains(filter)
                        && !commit.author.to_lowercase().contains(filter)
                    {
                        continue;
                    }
                    count += 1;
                    let authored = DateTime::from_timestamp(commit.committed_at, 0)
                        .map_or_else(String::new, |t| t.format("%Y-%m-%d").to_string());
                    let mut row = LayoutJob::default();
                    row.append(
                        &commit.id.as_str()[..8],
                        0.,
                        TextFormat::simple(FontId::monospace(14.), theme::ACCENT),
                    );
                    row.append(
                        &commit.subject,
                        10.,
                        TextFormat::simple(FontId::proportional(14.), theme::TEXT),
                    );
                    let button = Button::new((row, Atom::grow()))
                        .truncate()
                        .min_size(vec2(ui.available_width(), 34.))
                        .frame_when_inactive(false);
                    let tip = format!(
                        "{}\n{}   {}\n{}",
                        commit.id, commit.author, authored, commit.subject
                    );
                    if ui.add(button).on_hover_text(tip).clicked() {
                        choice = Some(commit.id.to_string());
                    }
                }
                if count == 0 {
                    ui.label(theme::secondary("No matching commits on this page"));
                }
                if data.next.is_some() && ui.button("Load older commits").clicked() {
                    *action = Some(Action::More);
                }
            });
        choice
    }
}
