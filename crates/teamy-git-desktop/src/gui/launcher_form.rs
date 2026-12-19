use super::FolderBaseline;
use super::LauncherAction as Action;
use super::ReviewIcon;
use super::SessionLauncherState;
use super::theme;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker as Picker;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Key;
use eframe::egui::Layout;
use eframe::egui::Margin;
use eframe::egui::Modifiers;
use eframe::egui::RichText;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use std::mem;

impl SessionLauncherState {
    pub(super) fn setup(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        if ui.is_enabled() {
            self.drop_folders(ui);
        }
        let compact = Self::short_form(ui);
        if compact {
            ui.spacing_mut().item_spacing.y = 4.;
            ui.horizontal(|ui| {
                ui.label(theme::title("New review", 25.));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.open_button(ui, action);
                    if ui.available_width() > 96. {
                        ui.label(theme::secondary("Ctrl + Enter"));
                    }
                });
            });
            ui.add_space(6.);
        } else {
            ui.label(theme::title("New review", 32.));
            ui.label(
                RichText::new("Compare changes and leave private notes on the source.")
                    .size(16.)
                    .color(theme::MUTED),
            );
            ui.add_space(18.);
        }
        let tab = (ui.available_width() - 2. * ui.spacing().item_spacing.x) / 3.;
        ui.horizontal(|ui| {
            for (mode, label, icon) in [
                (LauncherMode::Commits, "Commits", ReviewIcon::Branch),
                (LauncherMode::Folders, "Folders", ReviewIcon::Folder),
                (LauncherMode::Github, "GitHub", ReviewIcon::Pull),
            ] {
                if icon.tab(ui, label, tab, self.mode == mode).clicked() {
                    self.mode = mode;
                }
            }
        });
        ui.add_space(if compact { 8. } else { 20. });
        let commits = self.mode == LauncherMode::Commits;
        if self.mode == LauncherMode::Github {
            self.github(ui, action);
        } else if commits {
            self.commits(ui, action);
        } else {
            self.folders(ui, action);
        }
        ui.add_space(if compact { 3. } else { 8. });
        self.options(ui, commits, action);
        if !compact {
            ui.add_space(12.);
            ui.separator();
            ui.add_space(12.);
            ui.horizontal(|ui| {
                self.open_button(ui, action);
                ui.add_space(4.);
                ui.label(theme::secondary("Ctrl + Enter"));
            });
        }
        if ui.is_enabled()
            && let Some(primary) = self.primary_action()
            && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter))
        {
            *action = Some(primary);
        }
    }

    pub(super) fn short_form(ui: &Ui) -> bool {
        ui.ctx().viewport_rect().height() < 650.
    }

    fn open_button(&self, ui: &mut Ui, action: &mut Option<Action>) {
        let tip = if self.needs_match() {
            "Choose a repository and a head folder, then enter a tag prefix"
        } else if self.mode == LauncherMode::Github {
            "Enter a public pull request link"
        } else if self.mode == LauncherMode::Commits {
            "Choose a repository and two revisions"
        } else if self.git_folder_base().is_some() {
            "Choose a repository, revision and updated folder"
        } else {
            "Choose two source folders"
        };
        let action_name = if self.needs_match() {
            "Match tags   →".to_owned()
        } else if self.is_batch() {
            format!("Compare {} pairs   →", self.folder_pairs.len())
        } else {
            "Open review   →".to_owned()
        };
        let primary = self.primary_action();
        if theme::primary(ui, &action_name, primary.is_some())
            .on_disabled_hover_text(tip)
            .clicked()
        {
            *action = primary;
        }
    }

    fn commits(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        Self::field(
            ui,
            "Repository",
            &mut self.repo_path,
            "Paste or drop a repository folder",
            Picker::Repository,
            action,
        );
        ui.add_space(12.);
        let base = |ui: &mut Ui, value: &mut String, action: &mut Option<Action>| {
            Self::field(ui, "Base", value, "main", Picker::BaseRevision, action);
        };
        let head = |ui: &mut Ui, value: &mut String, action: &mut Option<Action>| {
            Self::field(ui, "Head", value, "HEAD", Picker::HeadRevision, action);
        };
        if ui.available_width() < 470. {
            base(ui, &mut self.base, action);
            head(ui, &mut self.head, action);
        } else {
            ui.columns(2, |cols| {
                base(&mut cols[0], &mut self.base, action);
                head(&mut cols[1], &mut self.head, action);
            });
        }
        ui.add_space(2.);
        ui.label(theme::secondary(
            "Choose a branch, tag or commit. The review stays pinned when a branch moves.",
        ));
    }

    fn needs_match(&self) -> bool {
        self.tag_prefixes().is_some() && self.folder_pairs.is_empty()
    }

    fn primary_action(&self) -> Option<Action> {
        if self.needs_match() {
            self.can_match().then_some(Action::Pick(Picker::Pairs))
        } else {
            self.ready().then_some(Action::Open)
        }
    }

    pub(super) fn field(
        ui: &mut Ui,
        label: &str,
        value: &mut String,
        hint: &'static str,
        target: Picker,
        action: &mut Option<Action>,
    ) -> bool {
        let revision = matches!(target, Picker::BaseRevision | Picker::HeadRevision);
        let name = ui
            .horizontal(|ui| {
                let name = ui.label(theme::title(label, 15.));
                if !revision && !value.is_empty() {
                    theme::path_tail(ui, value, 3);
                }
                name
            })
            .inner;
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 82. - ui.spacing().item_spacing.x).max(50.);
            let edit = TextEdit::singleline(value)
                .margin(Margin::symmetric(11, 9))
                .hint_text(hint);
            let response = ui.add_sized([width, 38.], edit).labelled_by(name.id);
            let changed = response.changed();
            if !value.is_empty() {
                response.on_hover_text(value.as_str());
            }
            if theme::action(ui, if revision { "Choose" } else { "Browse" }).clicked() {
                *action = Some(Action::Pick(target));
            }
            changed
        })
        .inner
    }

    fn options(&mut self, ui: &mut Ui, commits: bool, action: &mut Option<Action>) {
        ui.horizontal_wrapped(|ui| {
            if !self.is_batch() {
                let label = if self.advanced {
                    "−  More options"
                } else {
                    "+  More options"
                };
                if ui
                    .add(Button::new(theme::secondary(label)).frame_when_inactive(false))
                    .clicked()
                {
                    self.advanced = !self.advanced;
                }
            }
            if self.mode == LauncherMode::Folders
                && self.git_folder_base().is_none()
                && !self.needs_match()
                && ui
                    .add_enabled(
                        self.can_match(),
                        Button::new(if self.is_batch() || self.tag_prefixes().is_some() {
                            "Edit selection"
                        } else {
                            "Match subfolders"
                        }),
                    )
                    .on_hover_text("Choose folder pairs or their src directories")
                    .on_disabled_hover_text("Choose both folders first")
                    .clicked()
            {
                *action = Some(Action::Pick(Picker::Pairs));
            }
            if self.mode != LauncherMode::Github
                && !self.has_git_base()
                && ui
                    .add(Button::new(theme::secondary("Swap sides")).frame_when_inactive(false))
                    .clicked()
            {
                if commits {
                    mem::swap(&mut self.base, &mut self.head);
                } else {
                    mem::swap(&mut self.base_folder, &mut self.head_folder);
                }
            }
        });
        if self.advanced && !self.is_batch() {
            let count = if commits { 3 } else { 1 };
            ui.columns(count, |cols| {
                let input = |ui: &mut Ui, name: &str, value: &mut String, hint: &'static str| {
                    let label = ui.label(theme::secondary(name));
                    ui.add(
                        TextEdit::singleline(value)
                            .margin(7)
                            .hint_text(hint)
                            .desired_width(f32::INFINITY),
                    )
                    .labelled_by(label.id);
                };
                input(
                    &mut cols[0],
                    "Session ID",
                    &mut self.session_id,
                    "Automatic",
                );
                if commits {
                    input(
                        &mut cols[1],
                        "Merge base",
                        &mut self.merge_base,
                        "Automatic",
                    );
                    input(&mut cols[2], "PR number", &mut self.pr_number, "Optional");
                }
            });
        }
    }

    fn drop_folders(&mut self, ui: &Ui) {
        ui.input(|input| {
            let mut paths = input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().display().to_string());
            let Some(first) = paths.next() else { return };
            if let Some(second) = paths.next() {
                self.mode = LauncherMode::Folders;
                self.switch_baseline(FolderBaseline::Folder);
                self.base_folder = first;
                self.head_folder = second;
            } else if self.mode != LauncherMode::Folders {
                self.mode = LauncherMode::Commits;
                self.repo_path = first;
            } else {
                if self.tag_prefixes().is_some() {
                    self.clear_pairs();
                }
                if self.base_folder.is_empty() {
                    self.base_folder = first;
                } else {
                    self.head_folder = first;
                }
            }
        });
    }
}
