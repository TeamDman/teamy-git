use super::LauncherAction as Action;
use super::LauncherScreen;
use super::ReviewIcon;
use super::ReviewLabel;
use super::teamy_git_route::TeamyGitRoute;
use super::theme;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker as Picker;
use crate::operations::WorkspaceOperation;
use eframe::egui::Align;
use eframe::egui::Atom;
use eframe::egui::Button;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Layout;
use eframe::egui::Margin;
use eframe::egui::Modifiers;
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::Stroke;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::vec2;
use std::path::Path;

fn section_card(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(Stroke::new(
            1.0,
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        ))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui);
        });
}

fn section_heading(ui: &mut Ui, heading: &str) {
    ui.label(
        RichText::new(heading)
            .size(12.0)
            .strong()
            .color(ui.visuals().weak_text_color()),
    );
}

fn show_notice(ui: &mut Ui, notice: &mut Option<String>) {
    if let Some(message) = notice.as_deref() {
        let dismissed = ui
            .horizontal_wrapped(|ui| {
                let dismiss = ui.button("Dismiss").clicked();
                ui.colored_label(theme::WARNING, message);
                dismiss
            })
            .inner;
        if dismissed {
            *notice = None;
        }
        ui.add_space(10.0);
    }
}

impl LauncherScreen {
    /// Mockup Home view: Start a review + Recent reviews + Workspace folders.
    pub(super) fn show_shell_home(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
    ) -> (Option<Action>, Option<TeamyGitRoute>) {
        let mut action = None;
        let mut navigate = None;
        ScrollArea::vertical()
            .id_salt("shell-home")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_notice(ui, notice);
                ui.horizontal(|ui| {
                    ReviewIcon::brand(ui);
                    ui.add_space(6.0);
                    ui.label(theme::title("Teamy Git", 26.0));
                });
                ui.add_space(14.0);

                // Card 1: START A REVIEW
                section_card(ui, |ui| {
                    section_heading(ui, "START A REVIEW");
                    ui.add_space(8.0);
                    let width = ((ui.available_width() - 3.0 * ui.spacing().item_spacing.x) / 4.0)
                        .max(84.0);
                    ui.horizontal(|ui| {
                        for (mode, label, icon) in [
                            (LauncherMode::Commits, "Commits", ReviewIcon::Branch),
                            (LauncherMode::Folders, "Folders", ReviewIcon::Folder),
                            (LauncherMode::Jars, "JARs", ReviewIcon::Archive),
                            (LauncherMode::Github, "GitHub", ReviewIcon::Pull),
                        ] {
                            if icon.tab(ui, label, width, false).clicked() {
                                self.form.mode = mode;
                                self.picker = None;
                                navigate = Some(TeamyGitRoute::CreateReview(mode));
                            }
                        }
                    });
                });
                ui.add_space(12.0);

                // Card 2: RECENT REVIEWS
                section_card(ui, |ui| {
                    ui.horizontal(|ui| {
                        section_heading(ui, "RECENT REVIEWS");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    Button::new(theme::secondary("Refresh"))
                                        .frame_when_inactive(false),
                                )
                                .clicked()
                            {
                                action = Some(Action::Refresh);
                            }
                            ui.checkbox(&mut self.show_archived, "Show archived");
                            ui.add(
                                TextEdit::singleline(&mut self.search)
                                    .desired_width(180.0)
                                    .hint_text("Search…"),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    self.show_review_list_rows(ui, 6, &mut action);
                    if self.form.sessions.len() > 6
                        && ui
                            .add(Button::new("View all reviews →").frame_when_inactive(false))
                            .clicked()
                    {
                        navigate = Some(TeamyGitRoute::Reviews);
                    }
                });
                ui.add_space(12.0);

                // Card 3: WORKSPACE FOLDERS
                section_card(ui, |ui| {
                    ui.horizontal(|ui| {
                        section_heading(ui, "WORKSPACE FOLDERS");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Find repository").clicked() {
                                let picker = if self.form.workspace.roots.is_empty() {
                                    Picker::Projects
                                } else {
                                    Picker::Workspace
                                };
                                action = Some(Action::Pick(picker));
                                navigate = Some(TeamyGitRoute::CreateReview(LauncherMode::Commits));
                            }
                            if ui.button("+ Add folder").clicked() {
                                #[cfg(windows)]
                                let add = Action::Browse(Picker::WorkspaceFolder);
                                #[cfg(not(windows))]
                                let add = Action::Pick(Picker::WorkspaceFolder);
                                action = Some(add);
                            }
                        });
                    });
                    ui.add_space(6.0);
                    self.show_workspace_roots_list(ui, &mut action);
                });
            });
        (action, navigate)
    }

    /// Mockup Create Review view: mode tabs + comparison form + Open review (or active picker).
    pub(super) fn show_shell_create_review(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
        route_mode: LauncherMode,
    ) -> (Option<Action>, Option<TeamyGitRoute>) {
        let mut action = None;
        let mut navigate = None;
        if self.picker.is_none() {
            self.form.mode = route_mode;
        }
        let previous_mode = self.form.mode;
        ScrollArea::vertical()
            .id_salt((
                "shell-create-review",
                self.picker.as_ref().map(|(target, _)| *target),
            ))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_notice(ui, notice);
                section_card(ui, |ui| {
                    if self.picker.is_some() {
                        self.choices(ui, &mut action);
                    } else {
                        self.form.setup(ui, &mut action);
                    }
                });
                if self.form.mode == LauncherMode::Folders && self.picker.is_none() {
                    ui.add_space(12.0);
                    section_card(ui, |ui| {
                        self.recent_folders(ui);
                    });
                }
            });
        if self.form.mode != previous_mode {
            navigate = Some(TeamyGitRoute::CreateReview(self.form.mode));
        }
        (action, navigate)
    }

    /// Mockup Reviews view: Find a review + Reviews table/list + Compare reviews.
    pub(super) fn show_shell_reviews(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
    ) -> Option<Action> {
        let mut action = None;
        let refresh =
            ui.is_enabled() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::R));
        if refresh {
            action = Some(Action::Refresh);
        }
        ScrollArea::vertical()
            .id_salt("shell-reviews")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_notice(ui, notice);
                ui.label(theme::title("Reviews", 26.0));
                ui.add_space(12.0);

                // Card 1: Find a review
                section_card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(theme::title("Find a review", 15.0));
                        ui.add(
                            TextEdit::singleline(&mut self.search)
                                .desired_width((ui.available_width() - 220.0).max(160.0))
                                .hint_text("Search…"),
                        );
                        if ui.button("Refresh").clicked() {
                            action = Some(Action::Refresh);
                        }
                    });
                    ui.add_space(4.0);
                    ui.checkbox(&mut self.show_archived, "Show archived");
                });
                ui.add_space(12.0);

                // Card 2: REVIEWS
                section_card(ui, |ui| {
                    section_heading(ui, "REVIEWS");
                    ui.add_space(6.0);
                    self.show_review_list_rows(ui, usize::MAX, &mut action);
                });
                ui.add_space(12.0);

                // Card 3: Compare reviews
                section_card(ui, |ui| {
                    let can_compare = self.form.sessions.len() >= 2 && self.picker.is_none();
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(can_compare, Button::new("Compare reviews"))
                            .clicked()
                        {
                            action = Some(Action::Compare);
                        }
                        ui.label(theme::secondary(if can_compare {
                            "Compare two saved reviews side by side (F6)"
                        } else {
                            "Open at least two reviews to compare them"
                        }));
                    });
                });
            });
        action
    }

    /// Mockup Workspace view: Workspace folders + Repositories + Find repository.
    pub(super) fn show_shell_workspace(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
        repo_search: &mut String,
    ) -> (Option<Action>, Option<TeamyGitRoute>) {
        let mut action = None;
        let mut navigate = None;
        ScrollArea::vertical()
            .id_salt("shell-workspace")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_notice(ui, notice);
                ui.label(theme::title("Workspace", 26.0));
                ui.add_space(12.0);

                // Card 1: WORKSPACE FOLDERS
                section_card(ui, |ui| {
                    ui.horizontal(|ui| {
                        section_heading(ui, "WORKSPACE FOLDERS");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("+ Add folder").clicked() {
                                #[cfg(windows)]
                                let add = Action::Browse(Picker::WorkspaceFolder);
                                #[cfg(not(windows))]
                                let add = Action::Pick(Picker::WorkspaceFolder);
                                action = Some(add);
                            }
                        });
                    });
                    ui.label(theme::secondary(
                        "Add folders to search your projects together",
                    ));
                    ui.add_space(6.0);
                    self.show_workspace_roots_list(ui, &mut action);
                });
                ui.add_space(12.0);

                // Card 2: REPOSITORIES
                section_card(ui, |ui| {
                    if let Some(route) = self.show_workspace_repositories(ui, repo_search) {
                        navigate = Some(route);
                    }
                });
                ui.add_space(12.0);

                // Card 3: Find repository
                section_card(ui, |ui| {
                    let find = Button::new((
                        "Find repository",
                        Atom::grow(),
                        theme::secondary("Ctrl+P").size(13.0),
                    ))
                    .min_size(vec2(220.0, 36.0));
                    if ui.add(find).clicked()
                        || (ui.is_enabled()
                            && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::P)))
                    {
                        let picker = if self.form.workspace.roots.is_empty() {
                            Picker::Projects
                        } else {
                            Picker::Workspace
                        };
                        action = Some(Action::Pick(picker));
                        navigate = Some(TeamyGitRoute::CreateReview(LauncherMode::Commits));
                    }
                });
            });
        (action, navigate)
    }

    fn show_workspace_repositories(
        &mut self,
        ui: &mut Ui,
        repo_search: &mut String,
    ) -> Option<TeamyGitRoute> {
        let mut navigate = None;
        section_heading(ui, "REPOSITORIES");
        ui.add_space(6.0);
        ui.add(
            TextEdit::singleline(repo_search)
                .desired_width(f32::INFINITY)
                .hint_text("Search workspace folders…"),
        );
        ui.add_space(6.0);
        let query = repo_search.trim().to_ascii_lowercase();
        let recent = WorkspaceOperation::recent_paths(&self.form.workspace, &self.form.sessions);
        let matching: Vec<_> = recent
            .into_iter()
            .filter(|path| query.is_empty() || path.to_ascii_lowercase().contains(&query))
            .collect();
        if matching.is_empty() {
            ui.label(theme::secondary(if query.is_empty() {
                "Open a repository or add a workspace folder to see repositories here."
            } else {
                "No matching repositories"
            }));
            return None;
        }
        for path in matching {
            let caption = Path::new(&path)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or(&path);
            ui.horizontal(|ui| {
                ReviewIcon::Folder.inline(ui, 16.0, theme::MUTED);
                let width = (ui.available_width() - 130.0).max(80.0);
                let clicked = ui
                    .add_sized(
                        [width, 30.0],
                        Button::new((caption, Atom::grow()))
                            .frame_when_inactive(false)
                            .truncate(),
                    )
                    .on_hover_text(&path)
                    .clicked();
                if clicked || ui.button("Open repository").clicked() {
                    self.form.mode = LauncherMode::Commits;
                    self.form.repo_path.clone_from(&path);
                    self.picker = None;
                    navigate = Some(TeamyGitRoute::CreateReview(LauncherMode::Commits));
                }
            });
        }
        navigate
    }

    fn show_review_list_rows(&self, ui: &mut Ui, limit: usize, action: &mut Option<Action>) {
        if let Some(error) = &self.form.load_error {
            ui.colored_label(theme::WARNING, error);
            return;
        }
        if self.form.sessions.is_empty() {
            ui.horizontal(|ui| {
                ReviewIcon::History.inline(ui, 20.0, theme::OUTLINE);
                ui.label(theme::secondary(
                    "No reviews yet. Open a comparison to save it here.",
                ));
            });
            return;
        }
        let query = &self.search;
        let mut shown = 0usize;
        for entry in &self.form.sessions {
            let archived = self
                .form
                .workspace
                .archived_reviews
                .iter()
                .any(|id| id == entry.session_id.as_str());
            if archived && !self.show_archived {
                continue;
            }
            let label = ReviewLabel::new(&entry.session_id, &entry.source);
            if !label.matches(query, &entry.session_id, &entry.source) {
                continue;
            }
            if shown >= limit {
                break;
            }
            shown += 1;
            if let Some(next) = Self::session_row(ui, entry, &label, archived) {
                *action = Some(next);
            }
        }
        if shown == 0 {
            ui.label(theme::secondary("No matching reviews"));
        }
    }

    fn show_workspace_roots_list(&self, ui: &mut Ui, action: &mut Option<Action>) {
        if let Some(error) = &self.form.workspace_error {
            ui.colored_label(theme::WARNING, error);
        }
        let roots = &self.form.workspace.roots;
        if roots.is_empty() {
            ui.label(theme::secondary("No workspace folders added yet."));
            return;
        }
        for root in roots {
            ui.horizontal(|ui| {
                ReviewIcon::Folder.inline(ui, 16.0, theme::MUTED);
                let name = Path::new(root)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(root);
                let width = (ui.available_width() - 48.0).max(80.0);
                if ui
                    .add_sized(
                        [width, 30.0],
                        Button::new((name, Atom::grow()))
                            .frame_when_inactive(false)
                            .truncate(),
                    )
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
    }
}
