use super::LauncherAction as Action;
use super::LauncherScreen;
use super::ReviewIcon;
use super::ReviewLabel;
use super::teamy_git_review_row::TeamyGitReviewRow;
use super::teamy_git_review_row_details::TeamyGitReviewRowDetails;
use super::teamy_git_route::TeamyGitRoute;
use super::teamy_git_workspace_repo_row::TeamyGitWorkspaceRepoRow;
use super::theme;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker as Picker;
use crate::domain::SessionId;
use crate::operations::WorkspaceOperation;
use cloud_terrastodon_ui_shell::reflected_table::ReflectedTable;
use cloud_terrastodon_ui_shell::reflected_table_column::ReflectedTableColumn;
use cloud_terrastodon_ui_shell::reflected_value::ReflectedValue;
use cloud_terrastodon_ui_shell::shell_icon::ShellIcon;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use eframe::egui::Align;
use eframe::egui::Atom;
use eframe::egui::Button;
use eframe::egui::Color32;
use eframe::egui::Frame;
use eframe::egui::Id;
use eframe::egui::Key;
use eframe::egui::Layout;
use eframe::egui::Margin;
use eframe::egui::Modifiers;
use eframe::egui::Painter;
use eframe::egui::Rect;
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::Stroke;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::vec2;
use std::collections::HashMap;
use std::path::Path;

fn paint_review_row_icon(painter: &Painter, rect: Rect, color: Color32) {
    ReviewIcon::File.paint(painter, rect, color);
}

fn paint_workspace_repo_icon(painter: &Painter, rect: Rect, color: Color32) {
    ReviewIcon::Folder.paint(painter, rect, color);
}

fn show_review_bulk_actions(
    ui: &mut Ui,
    rows: &[TeamyGitReviewRow],
    selected_reviews: &mut HashMap<Id, bool>,
    actions: &mut Vec<Action>,
) {
    let checked_rows: Vec<&TeamyGitReviewRow> = rows
        .iter()
        .filter(|row| {
            selected_reviews.get(&Id::new(("teamy-git-review", &row.session_id))) == Some(&true)
        })
        .collect();
    if checked_rows.is_empty() {
        return;
    }
    let active_selected: Vec<String> = checked_rows
        .iter()
        .filter(|row| !row.archived)
        .map(|row| row.session_id.clone())
        .collect();
    let archived_selected: Vec<String> = checked_rows
        .iter()
        .filter(|row| row.archived)
        .map(|row| row.session_id.clone())
        .collect();
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("{} selected", checked_rows.len()));
        if !active_selected.is_empty()
            && ui
                .button(format!("Archive selected ({})", active_selected.len()))
                .clicked()
        {
            for id in &active_selected {
                if let Ok(session_id) = SessionId::parse(id) {
                    actions.push(Action::Archive(session_id, true));
                }
            }
            selected_reviews.clear();
        }
        if !archived_selected.is_empty()
            && ui
                .button(format!("Restore selected ({})", archived_selected.len()))
                .clicked()
        {
            for id in &archived_selected {
                if let Ok(session_id) = SessionId::parse(id) {
                    actions.push(Action::Archive(session_id, false));
                }
            }
            selected_reviews.clear();
        }
        if ui.small_button("Clear selection").clicked() {
            selected_reviews.clear();
        }
    });
    ui.add_space(4.0);
}

fn open_review_row(row: ReflectedValue<'_>) -> Option<ShellTabOpen<TeamyGitRoute>> {
    let entry = row.get::<TeamyGitReviewRow>()?;
    let session_id = SessionId::parse(&entry.session_id).ok()?;
    Some(ShellTabOpen::Current(TeamyGitRoute::review(session_id)))
}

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
        let warning = theme::palette(ui).warning_color();
        let dismissed = ui
            .horizontal_wrapped(|ui| {
                let dismiss = ui.button("Dismiss").clicked();
                ui.colored_label(warning, message);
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

    /// Mockup Reviews view: reflected searchable/filterable/groupable/selectable table + bulk archive & Compare.
    pub(super) fn show_shell_reviews(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
        selected_reviews: &mut HashMap<Id, bool>,
    ) -> (Vec<Action>, Option<ShellTabOpen<TeamyGitRoute>>) {
        let mut actions = Vec::new();
        let refresh =
            ui.is_enabled() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::R));
        if refresh {
            actions.push(Action::Refresh);
        }
        show_notice(ui, notice);
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::title("Reviews", 26.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let can_compare = self.form.sessions.len() >= 2 && self.picker.is_none();
                if ui
                    .add_enabled(can_compare, Button::new("Compare reviews"))
                    .on_hover_text(if can_compare {
                        "Compare two saved reviews side by side (F6)"
                    } else {
                        "Open at least two reviews to compare them"
                    })
                    .clicked()
                {
                    actions.push(Action::Compare);
                }
                if ui.button("Refresh").clicked() {
                    actions.push(Action::Refresh);
                }
                ui.checkbox(&mut self.show_archived, "Show archived");
            });
        });
        ui.add_space(6.0);

        if let Some(error) = &self.form.load_error {
            ui.colored_label(theme::palette(ui).warning_color(), error);
            return (actions, None);
        }
        if self.form.sessions.is_empty() {
            let outline = theme::palette(ui).outline_color();
            section_card(ui, |ui| {
                ui.horizontal(|ui| {
                    ReviewIcon::History.inline(ui, 20.0, outline);
                    ui.label(theme::secondary(
                        "No reviews yet. Open a comparison to save it here.",
                    ));
                });
            });
            return (actions, None);
        }

        let rows: Vec<TeamyGitReviewRow> = self
            .form
            .sessions
            .iter()
            .filter_map(|entry| {
                let archived = self
                    .form
                    .workspace
                    .archived_reviews
                    .iter()
                    .any(|id| id == entry.session_id.as_str());
                if archived && !self.show_archived {
                    return None;
                }
                Some(TeamyGitReviewRow::from_entry(entry, archived))
            })
            .collect();

        show_review_bulk_actions(ui, &rows, selected_reviews, &mut actions);

        let columns = [
            ReflectedTableColumn::new("Review", "title")
                .with_width(260.0)
                .with_secondary_text("detail")
                .with_identifier("session_id")
                .with_shell_icon(|_, _| Some(ShellIcon::from_vector(paint_review_row_icon)))
                .with_navigation(open_review_row),
            ReflectedTableColumn::new("Kind", "kind")
                .with_width(102.0)
                .groupable(),
            ReflectedTableColumn::new("Repository", "repository")
                .with_width(180.0)
                .groupable(),
            ReflectedTableColumn::new("Status", "status")
                .with_width(96.0)
                .groupable(),
            ReflectedTableColumn::new("Reviewed", "reviewed_count").with_width(96.0),
            ReflectedTableColumn::new("Drafts", "draft_count").with_width(84.0),
            ReflectedTableColumn::new("Comparison", "comparison").with_width(170.0),
            ReflectedTableColumn::new("Updated", "updated_at").with_width(180.0),
        ];
        let mut details = TeamyGitReviewRowDetails::new(&self.form.sessions);
        let navigation = ReflectedTable::new("teamy-git-reviews", &columns)
            .with_result_count()
            .with_search_hint("Search reviews, repositories, kinds, or IDs")
            .initially_sorted_by("updated_at")
            .initially_descending()
            .show_explorable_with_details(
                ui,
                &rows,
                |row| Id::new(("teamy-git-review", &row.session_id)),
                selected_reviews,
                |_| {},
                &mut details,
            );
        actions.extend(details.actions);
        (actions, navigation)
    }

    /// Mockup Workspace view: Workspace folders card + reflected Repositories table.
    pub(super) fn show_shell_workspace(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
    ) -> (Option<Action>, Option<TeamyGitRoute>) {
        let mut action = None;
        let mut navigate = None;
        show_notice(ui, notice);
        ui.label(theme::title("Workspace", 26.0));
        ui.add_space(10.0);

        // Card 1: WORKSPACE FOLDERS
        section_card(ui, |ui| {
            ui.horizontal(|ui| {
                section_heading(ui, "WORKSPACE FOLDERS");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let find = Button::new((
                        "Find repository",
                        Atom::grow(),
                        theme::secondary("Ctrl+P").size(12.0),
                    ))
                    .min_size(vec2(170.0, 26.0));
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
            ui.add_space(4.0);
            ScrollArea::vertical()
                .id_salt("workspace-roots-list")
                .max_height(150.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    self.show_workspace_roots_list(ui, &mut action);
                });
        });
        ui.add_space(10.0);

        // Reflected Repositories table directly in the viewport so footer docks cleanly.
        section_heading(ui, "REPOSITORIES");
        ui.add_space(4.0);
        if let Some(route) = self.show_workspace_repositories(ui) {
            navigate = Some(route);
        }
        (action, navigate)
    }

    fn show_workspace_repositories(&mut self, ui: &mut Ui) -> Option<TeamyGitRoute> {
        let recent = WorkspaceOperation::recent_paths(&self.form.workspace, &self.form.sessions);
        if recent.is_empty() {
            ui.label(theme::secondary(
                "Open a repository or add a workspace folder to see repositories here.",
            ));
            return None;
        }
        let rows: Vec<TeamyGitWorkspaceRepoRow> = recent
            .into_iter()
            .map(|path| TeamyGitWorkspaceRepoRow::from_path(path, &self.form.sessions))
            .collect();
        let columns = [
            ReflectedTableColumn::<()>::new("Repository", "name")
                .with_width(220.0)
                .with_shell_icon(|_, _| Some(ShellIcon::from_vector(paint_workspace_repo_icon)))
                .with_row_link(),
            ReflectedTableColumn::new("Parent folder", "parent_folder")
                .with_width(260.0)
                .groupable(),
            ReflectedTableColumn::new("Path", "path").with_width(340.0),
            ReflectedTableColumn::new("Reviews", "review_count").with_width(96.0),
        ];
        let mut selected_path = None;
        let _ = ReflectedTable::new("teamy-git-workspace-repos", &columns)
            .without_selection()
            .with_result_count()
            .with_search_hint("Search repositories or parent folders")
            .initially_sorted_by("name")
            .show_explorable_with_activation(
                ui,
                &rows,
                |row| Id::new(("teamy-git-workspace-repo", &row.path)),
                &mut HashMap::new(),
                |row| {
                    selected_path = Some(row.path.display().to_string());
                },
            );
        if let Some(path) = selected_path {
            self.form.mode = LauncherMode::Commits;
            self.form.repo_path = path;
            self.picker = None;
            return Some(TeamyGitRoute::CreateReview(LauncherMode::Commits));
        }
        None
    }

    fn show_review_list_rows(&self, ui: &mut Ui, limit: usize, action: &mut Option<Action>) {
        let palette = theme::palette(ui);
        if let Some(error) = &self.form.load_error {
            ui.colored_label(palette.warning_color(), error);
            return;
        }
        if self.form.sessions.is_empty() {
            ui.horizontal(|ui| {
                ReviewIcon::History.inline(ui, 20.0, palette.outline_color());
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
        let palette = theme::palette(ui);
        if let Some(error) = &self.form.workspace_error {
            ui.colored_label(palette.warning_color(), error);
        }
        let roots = &self.form.workspace.roots;
        if roots.is_empty() {
            ui.label(theme::secondary("No workspace folders added yet."));
            return;
        }
        for root in roots {
            ui.horizontal(|ui| {
                ReviewIcon::Folder.inline(ui, 16.0, palette.muted_color());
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
