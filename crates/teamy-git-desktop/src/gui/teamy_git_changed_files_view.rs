use super::AttachedReviewSession;
use super::ReviewBody;
use super::ReviewGuiApp;
use super::ReviewIcon;
use super::UiAction;
use super::teamy_git_changed_file_row::TeamyGitChangedFileRow;
use super::teamy_git_changed_file_row_details::TeamyGitChangedFileRowDetails;
use super::teamy_git_folder_node::TeamyGitFolderNode;
use super::teamy_git_folder_tree_table::TeamyGitFolderTreeFilters;
use super::teamy_git_folder_tree_table::TeamyGitFolderTreeTable;
use super::teamy_git_route::TeamyGitRoute;
use super::teamy_git_table_semantics::TeamyGitTableSemantics;
use super::theme;
use crate::domain::ExplorerAction;
use crate::domain::ExplorerLayout;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::SessionId;
use cloud_terrastodon_ui_shell::reflected_table::ReflectedTable;
use cloud_terrastodon_ui_shell::reflected_table_column::ReflectedTableColumn;
use cloud_terrastodon_ui_shell::reflected_value::ReflectedValue;
use cloud_terrastodon_ui_shell::reflected_value_presentation::ReflectedValuePresentation;
use cloud_terrastodon_ui_shell::shell_icon::ShellIcon;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::CentralPanel;
use eframe::egui::Checkbox;
use eframe::egui::Color32;
use eframe::egui::FontId;
use eframe::egui::Frame;
use eframe::egui::Id;
use eframe::egui::Layout;
use eframe::egui::Margin;
use eframe::egui::Painter;
use eframe::egui::Panel;
use eframe::egui::Rect;
use eframe::egui::RichText;
use eframe::egui::TextWrapMode;
use eframe::egui::Ui;
use eframe::egui::UiBuilder;
use eframe::egui::vec2;
use std::collections::HashMap;
use std::collections::HashSet;
use std::time::Duration;

fn paint_changed_file_icon(painter: &Painter, rect: Rect, color: Color32) {
    ReviewIcon::File.paint(painter, rect, color);
}

fn open_changed_file_row(row: ReflectedValue<'_>) -> Option<ShellTabOpen<TeamyGitRoute>> {
    let entry = row.get::<TeamyGitChangedFileRow>()?;
    let session_id = SessionId::parse(&entry.session_id).ok()?;
    Some(ShellTabOpen::Current(TeamyGitRoute::review_file(
        session_id,
        entry.path.clone(),
    )))
}

fn render_change_cell(ui: &mut Ui, value: ReflectedValue<'_>) {
    let Some(change) = value.get::<String>() else {
        return;
    };
    let palette = theme::palette(ui);
    let (marker, color) = TeamyGitChangedFileRow::marker_for_label(change, &palette);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(
            RichText::new(marker)
                .font(FontId::monospace(12.5))
                .strong()
                .color(color),
        );
        ui.label(RichText::new(change).color(color));
    });
}

fn render_review_state_cell(ui: &mut Ui, value: ReflectedValue<'_>) {
    let Some(state) = value.get::<String>() else {
        return;
    };
    let palette = theme::palette(ui);
    if state == "Reviewed" {
        ui.label(RichText::new("✓ Reviewed").color(palette.added_color()));
    } else {
        ui.label(RichText::new("Pending").color(palette.muted_color()));
    }
}

fn render_added_cell(ui: &mut Ui, value: ReflectedValue<'_>) {
    let Some(&count) = value.get::<usize>() else {
        return;
    };
    let palette = theme::palette(ui);
    if count > 0 {
        ui.label(
            RichText::new(format!("+{count}"))
                .font(FontId::monospace(12.5))
                .color(palette.added_color()),
        );
    } else {
        ui.label(
            RichText::new("0")
                .font(FontId::monospace(12.5))
                .color(palette.muted_color()),
        );
    }
}

fn render_removed_cell(ui: &mut Ui, value: ReflectedValue<'_>) {
    let Some(&count) = value.get::<usize>() else {
        return;
    };
    let palette = theme::palette(ui);
    if count > 0 {
        ui.label(
            RichText::new(format!("−{count}"))
                .font(FontId::monospace(12.5))
                .color(palette.removed_color()),
        );
    } else {
        ui.label(
            RichText::new("0")
                .font(FontId::monospace(12.5))
                .color(palette.muted_color()),
        );
    }
}

fn show_bulk_review_actions(
    ui: &mut Ui,
    rows: &[TeamyGitChangedFileRow],
    selected: &mut HashMap<Id, bool>,
    dirty: bool,
    status_updates: &mut Vec<(RepoRelativePath, ReviewStatus)>,
) {
    let checked_rows: Vec<&TeamyGitChangedFileRow> = rows
        .iter()
        .filter(|row| {
            selected.get(&TeamyGitChangedFileRow::row_id(row.path.as_str())) == Some(&true)
        })
        .collect();
    if checked_rows.is_empty() {
        return;
    }
    let pending_paths: Vec<RepoRelativePath> = checked_rows
        .iter()
        .filter(|row| !row.is_reviewed())
        .map(|row| row.path.clone())
        .collect();
    let reviewed_paths: Vec<RepoRelativePath> = checked_rows
        .iter()
        .filter(|row| row.is_reviewed())
        .map(|row| row.path.clone())
        .collect();
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("{} selected", checked_rows.len()));
        if !pending_paths.is_empty()
            && ui
                .add_enabled(
                    !dirty,
                    Button::new(format!("Mark reviewed ({})", pending_paths.len())),
                )
                .on_disabled_hover_text(ReviewGuiApp::DIRTY_HINT)
                .clicked()
        {
            for path in &pending_paths {
                status_updates.push((path.clone(), ReviewStatus::Reviewed));
            }
            selected.clear();
        }
        if !reviewed_paths.is_empty()
            && ui
                .add_enabled(
                    !dirty,
                    Button::new(format!("Mark pending ({})", reviewed_paths.len())),
                )
                .on_disabled_hover_text(ReviewGuiApp::DIRTY_HINT)
                .clicked()
        {
            for path in &reviewed_paths {
                status_updates.push((path.clone(), ReviewStatus::Pending));
            }
            selected.clear();
        }
        if ui.small_button("Clear selection").clicked() {
            selected.clear();
        }
    });
    ui.add_space(4.0);
}

fn debounce_hover_target(
    ui: &Ui,
    candidate: &mut Option<(RepoRelativePath, f64)>,
    hovered: Option<RepoRelativePath>,
    enabled: bool,
) -> Option<RepoRelativePath> {
    let Some(path) = hovered.filter(|_| enabled && !ui.input(|input| input.pointer.any_down()))
    else {
        *candidate = None;
        return None;
    };
    let now = ui.input(|input| input.time);
    let start = match candidate {
        Some((old, start)) if old == &path => *start,
        _ => {
            *candidate = Some((path.clone(), now));
            now
        }
    };
    let remaining = 0.12 - (now - start);
    if remaining > 0.0 {
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(remaining));
        None
    } else {
        Some(path)
    }
}

fn show_flat_changed_files_table(
    ui: &mut Ui,
    session_id: &SessionId,
    review: &AttachedReviewSession,
    rows: &[TeamyGitChangedFileRow],
    selected: &mut HashMap<Id, bool>,
    status_updates: &mut Vec<(RepoRelativePath, ReviewStatus)>,
) -> (
    Option<ShellTabOpen<TeamyGitRoute>>,
    Option<RepoRelativePath>,
) {
    let dirty = review.state.editor.dirty;
    show_bulk_review_actions(ui, rows, selected, dirty, status_updates);

    let columns = [
        ReflectedTableColumn::new("Change", "change")
            .with_width(110.0)
            .groupable()
            .with_cell_renderer(render_change_cell),
        ReflectedTableColumn::new("File", "path")
            .with_key("file")
            .with_width(270.0)
            .with_presentation(ReflectedValuePresentation::Custom(
                TeamyGitTableSemantics::PATH_FILE_NAME.to_owned(),
            ))
            .with_secondary_text("folder")
            .with_identifier("path")
            .with_shell_icon(|_, _| Some(ShellIcon::from_vector(paint_changed_file_icon)))
            .with_navigation(open_changed_file_row),
        ReflectedTableColumn::new("Review state", "review_state")
            .with_width(116.0)
            .groupable()
            .with_cell_renderer(render_review_state_cell),
        ReflectedTableColumn::new("Added", "added_lines")
            .with_width(86.0)
            .with_cell_renderer(render_added_cell),
        ReflectedTableColumn::new("Removed", "removed_lines")
            .with_width(92.0)
            .with_cell_renderer(render_removed_cell),
        ReflectedTableColumn::new("Diff stat", "diff_stat")
            .with_width(112.0)
            .with_presentation(ReflectedValuePresentation::Custom(
                TeamyGitTableSemantics::DIFF_COMPACT.to_owned(),
            ))
            .hidden_by_default(),
        ReflectedTableColumn::new("Folder", "folder")
            .with_width(220.0)
            .groupable(),
        ReflectedTableColumn::new("Detail", "detail")
            .with_width(150.0)
            .hidden_by_default(),
        ReflectedTableColumn::new("Path", "path")
            .with_key("path")
            .with_width(320.0)
            .with_presentation(ReflectedValuePresentation::Custom(
                TeamyGitTableSemantics::PATH_FULL.to_owned(),
            ))
            .hidden_by_default(),
    ];

    let mut details =
        TeamyGitChangedFileRowDetails::new(session_id.clone(), &review.state.files, dirty);
    let table =
        ReflectedTable::with_semantics("teamy-git-changed-files", &columns, TeamyGitTableSemantics)
            .with_result_count()
            .with_search_hint("Search changed files, folders, or status")
            .initially_sorted_by("path");
    let navigation = table.show_explorable_with_details(
        ui,
        rows,
        |row| TeamyGitChangedFileRow::row_id(row.path.as_str()),
        selected,
        |_| {},
        &mut details,
    );
    status_updates.extend(details.status_updates);
    let hovered_file = table.hovered_row_id(ui).and_then(|hovered_id| {
        rows.iter()
            .find(|row| TeamyGitChangedFileRow::row_id(row.path.as_str()) == hovered_id)
            .map(|row| row.path.clone())
    });
    (navigation, hovered_file)
}

fn show_hover_preview_pane(
    ui: &mut Ui,
    session_id: &SessionId,
    review: &mut AttachedReviewSession,
    notice: &mut Option<String>,
) -> Option<ShellTabOpen<TeamyGitRoute>> {
    let palette = theme::palette(ui);
    let mut navigation = None;
    let Some(current) = review.state.view.selected_file.clone() else {
        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            ui.label(theme::secondary(
                "Hover over a file row to preview its diff here, or click a file to open it in a full tab.",
            ));
        });
        return None;
    };
    Panel::top("hover-preview-header")
        .frame(
            Frame::new()
                .fill(palette.canvas_color())
                .inner_margin(Margin::symmetric(14, 8)),
        )
        .show(ui, |ui| {
            let show_title = |ui: &mut Ui, review: &AttachedReviewSession| {
                ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                ui.label(
                    RichText::new(current.file_name())
                        .strong()
                        .color(palette.text_color()),
                )
                .on_hover_text(current.as_str());
                if let Some(file) = review.state.current_file() {
                    if file.added_line_count > 0 {
                        ui.colored_label(
                            palette.added_color(),
                            format!("+{}", file.added_line_count),
                        );
                    }
                    if file.deleted_line_count > 0 {
                        ui.colored_label(
                            palette.removed_color(),
                            format!("−{}", file.deleted_line_count),
                        );
                    }
                }
            };
            let mut show_actions =
                |ui: &mut Ui, review: &mut AttachedReviewSession, notice: &mut Option<String>| {
                    let open_link = ui.link("Open full tab →");
                    if let Some(open) = ShellTabOpen::from_navigation_response(&open_link, || {
                        TeamyGitRoute::review_file(session_id.clone(), current.clone())
                    }) {
                        navigation = Some(open);
                    }
                    if let Some(status) = review.state.review_progress().selected {
                        let mut reviewed = status == ReviewStatus::Reviewed;
                        if ui
                            .add_enabled(
                                !review.state.editor.dirty,
                                Checkbox::new(&mut reviewed, "Reviewed"),
                            )
                            .changed()
                        {
                            review.action(UiAction::ToggleReviewed, notice);
                        }
                    }
                };
            if ui.available_width() < 400.0 {
                ui.horizontal(|ui| show_title(ui, review));
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        show_actions(ui, review, notice);
                    });
                });
            } else {
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        show_actions(ui, review, notice);
                        let left_rect = ui.available_rect_before_wrap();
                        let mut left_ui = ui.new_child(
                            UiBuilder::new()
                                .max_rect(left_rect)
                                .layout(Layout::left_to_right(Align::Center)),
                        );
                        left_ui.shrink_clip_rect(left_rect);
                        show_title(&mut left_ui, review);
                    });
                });
            }
        });
    let click = CentralPanel::default()
        .frame(
            Frame::new()
                .fill(palette.canvas_color())
                .inner_margin(Margin::symmetric(14, 10)),
        )
        .show(ui, |ui| ReviewBody::show(ui, &mut review.state))
        .inner;
    review.apply_markdown_click(click, notice);
    navigation
}

impl ReviewGuiApp {
    /// Full-width reflection-rich `Change list` (`ReflectedTable`) or `Change tree`
    /// (hierarchical expanding folder tree with layer-by-layer `+`/`−`), plus optional
    /// side-by-side `Preview on hover`.
    #[expect(
        clippy::too_many_lines,
        reason = "Coordinates Change list, Change tree, layer controls, bulk review updates, and hover preview on one unified surface"
    )]
    pub(super) fn show_changed_files_view(
        &mut self,
        ui: &mut Ui,
        session_id: &SessionId,
        layout: ExplorerLayout,
    ) {
        let is_active = self
            .active
            .as_ref()
            .is_some_and(|active| active.state.session.session_id == *session_id);
        let review_ref = if is_active {
            self.active.as_ref()
        } else {
            self.open_reviews.get(session_id)
        };
        let Some(review_ro) = review_ref else {
            return;
        };

        let all_rows: Vec<TeamyGitChangedFileRow> = review_ro
            .state
            .files
            .iter()
            .map(|file| TeamyGitChangedFileRow::from_report(session_id, file))
            .collect();
        let total_added: usize = all_rows.iter().map(|row| row.added_lines).sum();
        let total_removed: usize = all_rows.iter().map(|row| row.removed_lines).sum();
        let progress = review_ro.state.review_progress();
        let hover_preview = review_ro.state.view.explorer_hover_preview;
        let view_revision = review_ro.state.view.view_revision;
        let palette = theme::palette(ui);

        let mut folder_filters = TeamyGitFolderTreeFilters::load(ui, session_id);
        let filtered_tree_rows: Vec<TeamyGitChangedFileRow> = if layout == ExplorerLayout::Tree {
            all_rows
                .iter()
                .filter(|row| folder_filters.matches(row))
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        let folder_root = (layout == ExplorerLayout::Tree)
            .then(|| TeamyGitFolderNode::build_root(&filtered_tree_rows, folder_filters.sort));

        let expanded_set: &mut HashSet<String> = self
            .folder_tree_expanded
            .entry(session_id.clone())
            .or_default();
        if let Some(root) = &folder_root
            && !self.folder_tree_initialized.contains(session_id)
        {
            self.folder_tree_initialized.insert(session_id.clone());
            // Start with layer 0 expanded so the first inner table is immediately visible.
            let _ = root.expand_one_layer(expanded_set);
        }

        let mut explorer_action = None;
        let mut status_updates: Vec<(RepoRelativePath, ReviewStatus)> = Vec::new();
        let mut navigation: Option<ShellTabOpen<TeamyGitRoute>> = None;
        let mut hovered_file: Option<RepoRelativePath> = None;

        // Top workspace bar (unified canvas fill, crisp 1px bottom divider)
        Panel::top("changed-files-workspace-bar")
            .frame(
                Frame::new()
                    .fill(palette.canvas_color())
                    .inner_margin(Margin::symmetric(18, 10)),
            )
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if let Some(root) = &folder_root {
                        let next_expand = root.next_expandable_layer(expanded_set);
                        let deepest_expanded = root.deepest_expanded_layer(expanded_set);
                        let expand_tip = next_expand.map_or_else(
                            || "All folder layers expanded".to_owned(),
                            |layer| format!("Expand folder layer {}", layer + 1),
                        );
                        if ui
                            .add_enabled(
                                next_expand.is_some(),
                                Button::new("+").min_size(vec2(26.0, 22.0)),
                            )
                            .on_hover_text(&expand_tip)
                            .on_disabled_hover_text("All folder layers expanded")
                            .clicked()
                        {
                            let _ = root.expand_one_layer(expanded_set);
                        }
                        let collapse_tip = deepest_expanded.map_or_else(
                            || "All folder layers collapsed".to_owned(),
                            |layer| format!("Collapse folder layer {}", layer + 1),
                        );
                        if ui
                            .add_enabled(
                                deepest_expanded.is_some(),
                                Button::new("−").min_size(vec2(26.0, 22.0)),
                            )
                            .on_hover_text(&collapse_tip)
                            .on_disabled_hover_text("All folder layers collapsed")
                            .clicked()
                        {
                            let _ = root.collapse_one_layer(expanded_set);
                        }
                        ui.separator();
                    }
                    let mut preview_enabled = hover_preview;
                    if ui
                        .checkbox(&mut preview_enabled, "Preview on hover")
                        .on_hover_text(
                            "Split the view to preview the diff of whichever changed file row is under the pointer",
                        )
                        .changed()
                    {
                        explorer_action = Some(ExplorerAction::HoverPreview(preview_enabled));
                    }

                    let files_summary = if all_rows.len() == 1 {
                        "1 file".to_owned()
                    } else {
                        format!("{} files", all_rows.len())
                    };
                    let reviewed_summary =
                        format!("{}/{} reviewed", progress.reviewed_count, progress.file_count);
                    if ui.available_size_before_wrap().x >= 220.0 {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(theme::secondary(&reviewed_summary).size(12.5));
                            if total_removed > 0 {
                                ui.colored_label(
                                    palette.removed_color(),
                                    RichText::new(format!("−{total_removed}"))
                                        .font(FontId::monospace(12.5)),
                                );
                            }
                            if total_added > 0 {
                                ui.colored_label(
                                    palette.added_color(),
                                    RichText::new(format!("+{total_added}"))
                                        .font(FontId::monospace(12.5)),
                                );
                            }
                            ui.label(theme::secondary(&files_summary).size(12.5));
                        });
                    } else {
                        ui.label(theme::secondary(&files_summary).size(12.5));
                        if total_added > 0 {
                            ui.colored_label(
                                palette.added_color(),
                                RichText::new(format!("+{total_added}"))
                                    .font(FontId::monospace(12.5)),
                            );
                        }
                        if total_removed > 0 {
                            ui.colored_label(
                                palette.removed_color(),
                                RichText::new(format!("−{total_removed}"))
                                    .font(FontId::monospace(12.5)),
                            );
                        }
                        ui.label(theme::secondary(&reviewed_summary).size(12.5));
                    }
                });
            });

        // Main body: full-width table when Preview on hover is off, or split Table | Preview when on.
        let render_table = |ui: &mut Ui,
                            review: &AttachedReviewSession,
                            selected: &mut HashMap<Id, bool>,
                            expanded: &mut HashSet<String>,
                            filters: &mut TeamyGitFolderTreeFilters,
                            updates: &mut Vec<(RepoRelativePath, ReviewStatus)>|
         -> (
            Option<ShellTabOpen<TeamyGitRoute>>,
            Option<RepoRelativePath>,
        ) {
            if layout == ExplorerLayout::Tree
                && let Some(root) = &folder_root
            {
                let tree_table = TeamyGitFolderTreeTable::new(
                    session_id,
                    &review.state.files,
                    all_rows.len(),
                    filtered_tree_rows.len(),
                    hover_preview
                        .then_some(review.state.view.selected_file.as_ref())
                        .flatten(),
                    review.state.editor.dirty,
                );
                let outcome = tree_table.show(ui, root, filters, expanded);
                updates.extend(outcome.status_updates);
                (outcome.navigation, outcome.hovered_file)
            } else {
                show_flat_changed_files_table(ui, session_id, review, &all_rows, selected, updates)
            }
        };

        if hover_preview {
            let split_default = (ui.available_width() * 0.42).clamp(240.0, 560.0);
            let split_max = (ui.available_width() - 280.0).max(200.0);
            Panel::left("changed-files-table-pane")
                .resizable(true)
                .default_size(split_default)
                .min_size(200.0)
                .max_size(split_max)
                .frame(
                    Frame::new()
                        .fill(palette.canvas_color())
                        .inner_margin(Margin::symmetric(12, 10)),
                )
                .show(ui, |ui| {
                    let Some(review) = (if is_active {
                        self.active.as_ref()
                    } else {
                        self.open_reviews.get(session_id)
                    }) else {
                        return;
                    };
                    let expanded = self
                        .folder_tree_expanded
                        .entry(session_id.clone())
                        .or_default();
                    let (nav, hovered) = render_table(
                        ui,
                        review,
                        &mut self.selected_changed_files,
                        expanded,
                        &mut folder_filters,
                        &mut status_updates,
                    );
                    if navigation.is_none() {
                        navigation = nav;
                    }
                    if hovered_file.is_none() {
                        hovered_file = hovered;
                    }
                });
            CentralPanel::default()
                .frame(Frame::new().fill(palette.canvas_color()))
                .show(ui, |ui| {
                    let Some(review) = (if is_active {
                        self.active.as_mut()
                    } else {
                        self.open_reviews.get_mut(session_id)
                    }) else {
                        return;
                    };
                    if let Some(open) =
                        show_hover_preview_pane(ui, session_id, review, &mut self.notice)
                        && navigation.is_none()
                    {
                        navigation = Some(open);
                    }
                });
        } else {
            CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(palette.canvas_color())
                        .inner_margin(Margin::symmetric(18, 10)),
                )
                .show(ui, |ui| {
                    let Some(review) = (if is_active {
                        self.active.as_ref()
                    } else {
                        self.open_reviews.get(session_id)
                    }) else {
                        return;
                    };
                    let expanded = self
                        .folder_tree_expanded
                        .entry(session_id.clone())
                        .or_default();
                    let (nav, hovered) = render_table(
                        ui,
                        review,
                        &mut self.selected_changed_files,
                        expanded,
                        &mut folder_filters,
                        &mut status_updates,
                    );
                    if navigation.is_none() {
                        navigation = nav;
                    }
                    if hovered_file.is_none() {
                        hovered_file = hovered;
                    }
                });
        }

        if layout == ExplorerLayout::Tree {
            folder_filters.store(ui, session_id);
        }

        // Apply debounced hover preview when enabled and no explicit click occurred.
        let preview_target = debounce_hover_target(
            ui,
            &mut self.hover_preview_candidate,
            hovered_file,
            hover_preview && navigation.is_none(),
        );

        let review_mut = if is_active {
            self.active.as_mut()
        } else {
            self.open_reviews.get_mut(session_id)
        };
        if let Some(review) = review_mut {
            if let Some(action) = explorer_action
                && let Err(error) = review.state.configure_explorer(action, view_revision)
            {
                self.notice = Some(error.to_string());
            }
            if !status_updates.is_empty() {
                let mut mark_reviewed = Vec::new();
                let mut mark_pending = Vec::new();
                for (path, status) in status_updates {
                    match status {
                        ReviewStatus::Reviewed => mark_reviewed.push(path),
                        ReviewStatus::Pending => mark_pending.push(path),
                    }
                }
                if !mark_reviewed.is_empty() {
                    let rev = review.state.session.session_revision;
                    if let Err(error) =
                        review
                            .state
                            .mark(mark_reviewed, ReviewStatus::Reviewed, rev)
                    {
                        self.notice = Some(error.to_string());
                    }
                }
                if !mark_pending.is_empty() {
                    let rev = review.state.session.session_revision;
                    if let Err(error) = review.state.mark(mark_pending, ReviewStatus::Pending, rev)
                    {
                        self.notice = Some(error.to_string());
                    }
                }
            }
            if let Some(path) = preview_target
                && !review.state.editor.dirty
                && review.state.view.selected_file.as_ref() != Some(&path)
                && let Err(error) = review.state.preview_file(path)
            {
                self.notice = Some(error.to_string());
            }
        }
        if let Some(open) = navigation {
            self.shell_opens.push(open);
        }
    }
}
