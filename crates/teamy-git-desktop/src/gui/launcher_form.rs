use super::LauncherAction as Action;
use super::ReviewIcon;
use super::SessionLauncherState;
use super::theme;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker as Picker;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Key;
use eframe::egui::Label;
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
            && self.ready()
            && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter))
        {
            *action = Some(Action::Open);
        }
    }

    pub(super) fn short_form(ui: &Ui) -> bool {
        ui.ctx().viewport_rect().height() < 650.
    }

    fn open_button(&self, ui: &mut Ui, action: &mut Option<Action>) {
        let tip = if self.mode == LauncherMode::Github {
            "Enter a public pull request link"
        } else if self.mode == LauncherMode::Commits {
            "Choose a repository and two revisions"
        } else if self.git_folder_base().is_some() {
            "Choose a repository, revision and updated folder"
        } else {
            "Choose two source folders"
        };
        let action_name = if self.is_batch() {
            format!("Compare {} pairs   →", self.folder_pairs.len())
        } else {
            "Open review   →".to_owned()
        };
        if theme::primary(ui, &action_name, self.ready())
            .on_disabled_hover_text(tip)
            .clicked()
        {
            *action = Some(Action::Open);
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

    fn folder_baseline(&mut self, ui: &mut Ui) {
        let mut git = self.folder_base_commit.is_some();
        ui.horizontal(|ui| {
            ui.label(theme::secondary("Compare against"));
            ui.selectable_value(&mut git, false, "Folder");
            ui.selectable_value(&mut git, true, "Git revision")
                .on_hover_text(
                    "Read a local repository at a commit, branch or tag without checking it out",
                );
        });
        if git && self.folder_base_commit.is_none() {
            self.folder_base_commit = Some("HEAD".into());
            self.folder_pairs.clear();
        } else if !git {
            self.folder_base_commit = None;
            self.folder_base_prefix.clear();
        }
    }

    fn folder_pin(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        let Some(ref mut revision) = self.folder_base_commit else {
            return;
        };
        let mut commit = |ui: &mut Ui| {
            Self::field(
                ui,
                "Revision",
                revision,
                "HEAD",
                Picker::BaseRevision,
                action,
            );
        };
        let mut prefix = |ui: &mut Ui| {
            let label = ui
                .horizontal(|ui| ui.label(theme::title("Subdirectory", 15.)))
                .inner;
            let edit = TextEdit::singleline(&mut self.folder_base_prefix)
                .margin(Margin::symmetric(11, 9))
                .hint_text("Whole tree");
            ui.add_sized([ui.available_width(), 38.], edit)
                .labelled_by(label.id)
                .on_hover_text(
                    "Optional path inside this revision, for example platform/minecraft/src",
                );
        };
        if ui.available_width() < 402. {
            commit(ui);
            prefix(ui);
        } else {
            ui.columns(2, |cols| {
                commit(&mut cols[0]);
                prefix(&mut cols[1]);
            });
        }
    }

    fn folders(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        self.folder_baseline(ui);
        let git = self.folder_base_commit.is_some();
        let gap = if Self::short_form(ui) { 3. } else { 10. };
        ui.add_space(if git { 2. } else { gap });
        Self::field(
            ui,
            if git {
                "Base repository"
            } else {
                "Base folder"
            },
            &mut self.base_folder,
            if git {
                "Local repository root"
            } else {
                "Original source folder"
            },
            Picker::BaseFolder,
            action,
        );
        ui.add_space(gap);
        if git {
            self.folder_pin(ui, action);
            ui.add_space(gap);
        }
        Self::field(
            ui,
            "Head folder",
            &mut self.head_folder,
            "Updated source folder",
            Picker::HeadFolder,
            action,
        );
        ui.add_space(2.);
        if !self.folder_pairs.is_empty() {
            let key = self.single_pair().map_or_else(
                || format!("{} folder pairs", self.folder_pairs.len()),
                str::to_owned,
            );
            let clear = ui
                .horizontal(|ui| {
                    ui.label(theme::secondary("Compare only"));
                    let width = (ui.available_width() - 96.).max(55.);
                    ui.add_sized(
                        [width, 28.],
                        Label::new(theme::title(key, 15.).color(theme::ACCENT)).truncate(),
                    )
                    .on_hover_text(self.folder_pairs.join("\n"));
                    ui.button("Clear")
                        .on_hover_text("Compare the two whole folders instead")
                        .clicked()
                })
                .inner;
            if clear {
                self.folder_pairs.clear();
            }
        }
        let note = if git {
            "Uses committed files at the revision. The head includes ignored files and skips .git."
        } else if self.is_batch() {
            "Each pair gets a saved review. Matching snapshots keep your notes and progress."
        } else {
            "Includes ignored files and skips .git metadata. Changes are saved locally."
        };
        ui.label(theme::secondary(note).size(13.));
    }

    fn field(
        ui: &mut Ui,
        label: &str,
        value: &mut String,
        hint: &'static str,
        target: Picker,
        action: &mut Option<Action>,
    ) {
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
            if !value.is_empty() {
                response.on_hover_text(value.as_str());
            }
            if theme::action(ui, if revision { "Choose" } else { "Browse" }).clicked() {
                *action = Some(Action::Pick(target));
            }
        });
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
                && ui
                    .add_enabled(
                        self.ready(),
                        Button::new(if self.is_batch() {
                            "Edit selection"
                        } else {
                            "Match subfolders"
                        }),
                    )
                    .on_hover_text("Select shared folders or their src directories on both sides")
                    .on_disabled_hover_text("Choose both folders first")
                    .clicked()
            {
                *action = Some(Action::Pick(Picker::Pairs));
            }
            if self.mode != LauncherMode::Github
                && self.git_folder_base().is_none()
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
                self.folder_pairs.clear();
                self.folder_base_commit = None;
                self.folder_base_prefix.clear();
                self.base_folder = first;
                self.head_folder = second;
            } else if self.mode != LauncherMode::Folders {
                self.mode = LauncherMode::Commits;
                self.repo_path = first;
            } else if self.base_folder.is_empty() {
                self.base_folder = first;
            } else {
                self.head_folder = first;
            }
        });
    }
}
