use super::AttachedReviewSession;
use super::ReviewBody;
use super::ReviewGuiApp;
use super::ReviewIcon;
use super::UiAction;
use super::teamy_git_changed_file_row::TeamyGitChangedFileRow;
use super::teamy_git_changed_file_row_details::TeamyGitChangedFileRowDetails;
use super::teamy_git_folder_node::TeamyGitFolderNode;
use super::teamy_git_folder_tree_cell_renderer::TeamyGitFolderTreeCellRenderer;
use super::teamy_git_folder_tree_row::TeamyGitFolderTreeRow;
use super::teamy_git_folder_tree_row_details::TeamyGitFolderTreeRowDetails;
use super::teamy_git_route::TeamyGitRoute;
use super::teamy_git_table_semantics::TeamyGitTableSemantics;
use super::theme;
use crate::domain::ExplorerAction;
use crate::domain::ExplorerLayout;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::SessionId;
use crate::operations::ChangedFileReport;
use cloud_terrastodon_ui_shell::reflected_table::ReflectedTable;
use cloud_terrastodon_ui_shell::reflected_table_column::ReflectedTableColumn;
use cloud_terrastodon_ui_shell::reflected_table_columns_state::ReflectedTableColumnsState;
use cloud_terrastodon_ui_shell::reflected_table_hierarchy::ReflectedTableHierarchy;
use cloud_terrastodon_ui_shell::reflected_table_tree_state::ReflectedTableTreeState;
use cloud_terrastodon_ui_shell::reflected_value::ReflectedValue;
use cloud_terrastodon_ui_shell::reflected_value_presentation::ReflectedValuePresentation;
use cloud_terrastodon_ui_shell::shell_icon::ShellIcon;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use cloud_terrastodon_ui_shell::table_filter::TableFilter;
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
use std::collections::HashMap;
use std::time::Duration;

/// Shared persistence key for the virtualized `Change tree` table (`Manage columns`,
/// `ReflectedTableTreeState`, and `ReflectedObjectInspector` format).
pub(super) const FOLDER_TREE_TABLE_ID: &str = "teamy-git-folder-tree";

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
    tree_rows: Option<&[TeamyGitFolderTreeRow]>,
    selected: &mut HashMap<Id, bool>,
    dirty: bool,
    status_updates: &mut Vec<(RepoRelativePath, ReviewStatus)>,
) {
    let checked_folders: Vec<&RepoRelativePath> = tree_rows
        .into_iter()
        .flatten()
        .filter(|row| row.is_folder && selected.get(&row.row_id()) == Some(&true))
        .map(|row| &row.path)
        .collect();
    let checked_rows: Vec<&TeamyGitChangedFileRow> = rows
        .iter()
        .filter(|row| {
            let id = TeamyGitChangedFileRow::row_id(row.path.as_str());
            match selected.get(&id) {
                Some(true) => true,
                Some(false) => false,
                None => checked_folders
                    .iter()
                    .any(|folder| row.path.at_or_below(folder)),
            }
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
    show_bulk_review_actions(ui, rows, None, selected, dirty, status_updates);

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

fn open_folder_tree_row(row: ReflectedValue<'_>) -> Option<ShellTabOpen<TeamyGitRoute>> {
    let entry = row.get::<TeamyGitFolderTreeRow>()?;
    if entry.is_folder {
        return None;
    }
    let session_id = SessionId::parse(&entry.session_id).ok()?;
    Some(ShellTabOpen::Current(TeamyGitRoute::review_file(
        session_id,
        entry.path.clone(),
    )))
}

fn folder_tree_columns() -> [ReflectedTableColumn<ShellTabOpen<TeamyGitRoute>>; 7] {
    [
        ReflectedTableColumn::new("File / Folder", "path")
            .with_key("name")
            .with_width(300.0)
            .with_presentation(ReflectedValuePresentation::Custom(
                TeamyGitTableSemantics::PATH_FILE_NAME.to_owned(),
            ))
            .with_identifier("path")
            .with_navigation(open_folder_tree_row),
        ReflectedTableColumn::new("Change", "change")
            .with_key("change")
            .with_width(110.0),
        ReflectedTableColumn::new("Review state", "review_state")
            .with_key("review_state")
            .with_width(126.0),
        ReflectedTableColumn::new("Added", "added_lines")
            .with_key("added_lines")
            .with_width(86.0),
        ReflectedTableColumn::new("Removed", "removed_lines")
            .with_key("removed_lines")
            .with_width(92.0),
        ReflectedTableColumn::new("Diff stat", "diff_stat")
            .with_key("diff_stat")
            .with_width(112.0)
            .with_presentation(ReflectedValuePresentation::Custom(
                TeamyGitTableSemantics::DIFF_COMPACT.to_owned(),
            ))
            .hidden_by_default(),
        ReflectedTableColumn::new("Detail", "detail")
            .with_key("detail")
            .with_width(150.0)
            .hidden_by_default(),
    ]
}

#[expect(
    clippy::too_many_arguments,
    reason = "Coordinates virtualized folder tree rendering, selection, hover preview, and review status updates"
)]
fn show_folder_tree_table(
    ui: &mut Ui,
    session_id: &SessionId,
    files: &[ChangedFileReport],
    rows: &[TeamyGitChangedFileRow],
    previewed_file: Option<&RepoRelativePath>,
    dirty: bool,
    selected: &mut HashMap<Id, bool>,
    status_updates: &mut Vec<(RepoRelativePath, ReviewStatus)>,
) -> (
    Option<ShellTabOpen<TeamyGitRoute>>,
    Option<RepoRelativePath>,
) {
    if rows.is_empty() {
        ui.add_space(12.0);
        ui.label(theme::secondary("This comparison has no changed files."));
        return (None, None);
    }

    let tree_rows = TeamyGitFolderNode::flatten_rows(session_id, rows);
    show_bulk_review_actions(ui, rows, Some(&tree_rows), selected, dirty, status_updates);

    let columns = folder_tree_columns();
    let table_id = Id::new(FOLDER_TREE_TABLE_ID);
    let column_prefs = ReflectedTableColumnsState::load(ui.ctx(), table_id).reconcile(&columns);

    let key_of = |row: &TeamyGitFolderTreeRow| row.id.clone();
    let parent_of = |row: &TeamyGitFolderTreeRow| row.parent_id.clone();
    let is_folder = |row: &TeamyGitFolderTreeRow| row.is_folder;
    let hierarchy = ReflectedTableHierarchy::new("path", &key_of, &parent_of)
        .with_group_predicate(&is_folder)
        .folders_first()
        .initially_expanded_layers(1);

    let table =
        ReflectedTable::with_semantics(FOLDER_TREE_TABLE_ID, &columns, TeamyGitTableSemantics)
            .with_result_count()
            .with_search_hint("Search files, folders, or status")
            .initially_sorted_by("path");

    let search_query = table.search_text(ui).trim().to_ascii_lowercase();
    let filters_id = ui.id().with(table_id).with("filters");
    let has_filters = ui.data(|data| {
        data.get_temp::<Vec<TableFilter>>(filters_id)
            .is_some_and(|filters| !filters.is_empty())
    });
    let search_active = !search_query.is_empty() || has_filters;

    let mut details = TeamyGitFolderTreeRowDetails::new(session_id.clone(), files, dirty);
    let mut cell_renderer = TeamyGitFolderTreeCellRenderer::new(
        session_id,
        files,
        column_prefs,
        previewed_file,
        dirty,
        search_active,
        search_query,
    );

    let navigation = table.show_explorable_tree_with_details(
        ui,
        &tree_rows,
        &hierarchy,
        TeamyGitFolderTreeRow::row_id,
        selected,
        |_| {},
        Some(&mut details),
        Some(&mut cell_renderer),
    );

    if let Some(key) = cell_renderer.toggled_folder_key
        && !search_active
    {
        let mut tree_state = ReflectedTableTreeState::load(ui.ctx(), table_id);
        tree_state.toggle(&key);
        ReflectedTableTreeState::save(ui.ctx(), table_id, &tree_state);
    }

    status_updates.extend(cell_renderer.status_updates);
    status_updates.extend(details.status_updates);
    let hovered_file = table.hovered_row_id(ui).and_then(|hovered_id| {
        tree_rows
            .iter()
            .find(|row| !row.is_folder && row.row_id() == hovered_id)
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
                            updates: &mut Vec<(RepoRelativePath, ReviewStatus)>|
         -> (
            Option<ShellTabOpen<TeamyGitRoute>>,
            Option<RepoRelativePath>,
        ) {
            if layout == ExplorerLayout::Tree {
                show_folder_tree_table(
                    ui,
                    session_id,
                    &review.state.files,
                    &all_rows,
                    hover_preview
                        .then_some(review.state.view.selected_file.as_ref())
                        .flatten(),
                    review.state.editor.dirty,
                    selected,
                    updates,
                )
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
                    let (nav, hovered) = render_table(
                        ui,
                        review,
                        &mut self.selected_changed_files,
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
                    let (nav, hovered) = render_table(
                        ui,
                        review,
                        &mut self.selected_changed_files,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::FileChangeKind;
    use cloud_terrastodon_ui_shell::reflected_object_format::ReflectedObjectFormat;
    use cloud_terrastodon_ui_shell::reflected_object_inspector::ReflectedObjectInspector;
    use cloud_terrastodon_ui_shell::reflected_table_column_preference::ReflectedTableColumnPreference;
    use eframe::egui::Context;
    use eframe::egui::Event;
    use eframe::egui::FullOutput;
    use eframe::egui::Modifiers;
    use eframe::egui::PointerButton;
    use eframe::egui::Pos2;
    use eframe::egui::RawInput;
    use eframe::egui::Shape;
    use eframe::egui::vec2;
    use std::collections::HashSet;

    fn sample_report(
        path: &str,
        change_kind: FileChangeKind,
        status: ReviewStatus,
        added: usize,
        deleted: usize,
    ) -> ChangedFileReport {
        ChangedFileReport {
            path: RepoRelativePath::parse(path).unwrap(),
            old_path: None,
            change_kind,
            status,
            jar: None,
            base_mode: None,
            head_mode: None,
            base_blob_id: None,
            head_blob_id: None,
            text_equivalence: None,
            java_spacing: None,
            rust_formatting: false,
            added_line_count: added,
            deletion_count: deleted,
            deleted_line_count: deleted,
            base_anchorable: false,
            anchorable: true,
            non_anchorable_reason: None,
        }
    }

    fn click_at(pos: Pos2, modifiers: Modifiers) -> Vec<Event> {
        vec![
            Event::ModifiersChanged(modifiers),
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers,
            },
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers,
            },
        ]
    }

    fn text_rects(out: &FullOutput, label: &str) -> Vec<Rect> {
        out.shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.text() == label => {
                    Some(text.visual_bounding_rect())
                }
                _ => None,
            })
            .collect()
    }

    fn all_texts(out: &FullOutput) -> Vec<String> {
        out.shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    fn render_tree(
        ctx: &Context,
        session_id: &SessionId,
        reports: &[ChangedFileReport],
        selected: &mut HashMap<Id, bool>,
        search: Option<&str>,
        events: Vec<Event>,
    ) -> (
        FullOutput,
        Option<ShellTabOpen<TeamyGitRoute>>,
        Vec<(RepoRelativePath, ReviewStatus)>,
    ) {
        let rows: Vec<TeamyGitChangedFileRow> = reports
            .iter()
            .map(|report| TeamyGitChangedFileRow::from_report(session_id, report))
            .collect();
        let mut navigation = None;
        let mut updates = Vec::new();
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1040.0, 560.0))),
                events,
                ..Default::default()
            },
            |ui| {
                CentralPanel::default().show(ui, |ui| {
                    if let Some(query) = search {
                        let columns = folder_tree_columns();
                        ReflectedTable::with_semantics(
                            FOLDER_TREE_TABLE_ID,
                            &columns,
                            TeamyGitTableSemantics,
                        )
                        .set_search_text(ui, query.to_owned());
                    }
                    let (nav, _) = show_folder_tree_table(
                        ui,
                        session_id,
                        reports,
                        &rows,
                        None,
                        false,
                        selected,
                        &mut updates,
                    );
                    navigation = nav;
                });
            },
        );
        out.textures_delta.clear();
        (out, navigation, updates)
    }

    #[test]
    fn explorable_tree_expands_layers_draws_guides_and_toggles_folders() {
        let ctx = Context::default();
        theme::configure(&ctx);
        let session_id = SessionId::parse("sess-tree").unwrap();
        let reports = vec![
            sample_report(
                "README.md",
                FileChangeKind::Modified,
                ReviewStatus::Reviewed,
                2,
                1,
            ),
            sample_report(
                "sub/aafc/rg/aks/main.tf",
                FileChangeKind::Modified,
                ReviewStatus::Pending,
                5,
                2,
            ),
            sample_report(
                "sub/aafc/rg/ingress/traefik.tf",
                FileChangeKind::Added,
                ReviewStatus::Reviewed,
                10,
                0,
            ),
        ];
        let mut selected = HashMap::new();

        // Layer 1 is auto-expanded: compressed root `sub/aafc/rg` and its subfolders (`aks`, `ingress`)
        // plus root file `README.md` are visible; leaf files inside `aks` remain collapsed.
        let (initial, _, _) = render_tree(&ctx, &session_id, &reports, &mut selected, None, vec![]);
        let initial_texts = all_texts(&initial);
        for expected in ["sub/aafc/rg", "aks", "ingress", "README.md"] {
            assert!(
                initial_texts.iter().any(|t| t == expected),
                "missing {expected:?} in {initial_texts:?}"
            );
        }
        assert!(
            !initial_texts.iter().any(|t| t == "main.tf"),
            "deep file should start collapsed: {initial_texts:?}"
        );
        assert_eq!(text_rects(&initial, "File / Folder ↑").len(), 1);
        assert_eq!(text_rects(&initial, "Change ↕").len(), 1);
        assert!(
            text_rects(&initial, "sub/aafc/rg")[0].top()
                < text_rects(&initial, "README.md")[0].top(),
            "folders_first should keep folders above sibling files"
        );

        // Clicking "+" expands one more layer -> reveals `main.tf` & `traefik.tf` with vertical guide lines.
        let plus_center = text_rects(&initial, "+")[0].center();
        let _ = render_tree(
            &ctx,
            &session_id,
            &reports,
            &mut selected,
            None,
            click_at(plus_center, Modifiers::NONE),
        );
        let (expanded, _, _) =
            render_tree(&ctx, &session_id, &reports, &mut selected, None, vec![]);
        assert_eq!(text_rects(&expanded, "main.tf").len(), 1);
        assert_eq!(text_rects(&expanded, "traefik.tf").len(), 1);
        assert!(expanded.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            Shape::LineSegment { points: [a, b], .. } if (a.x - b.x).abs() < 0.01 && (b.y - a.y).abs() > 4.0
        )));

        // Clicking the folder text collapses it; clicking again expands it; "−" collapses one layer.
        let folder_center = text_rects(&expanded, "sub/aafc/rg")[0].center();
        let _ = render_tree(
            &ctx,
            &session_id,
            &reports,
            &mut selected,
            None,
            click_at(folder_center, Modifiers::NONE),
        );
        let (collapsed, _, _) =
            render_tree(&ctx, &session_id, &reports, &mut selected, None, vec![]);
        assert_eq!(text_rects(&collapsed, "aks").len(), 0);
        assert_eq!(text_rects(&collapsed, "main.tf").len(), 0);

        let _ = render_tree(
            &ctx,
            &session_id,
            &reports,
            &mut selected,
            None,
            click_at(folder_center, Modifiers::NONE),
        );
        let (reopened, _, _) =
            render_tree(&ctx, &session_id, &reports, &mut selected, None, vec![]);
        let minus_center = text_rects(&reopened, "−")[0].center();
        let _ = render_tree(
            &ctx,
            &session_id,
            &reports,
            &mut selected,
            None,
            click_at(minus_center, Modifiers::NONE),
        );
        let (stepped_back, _, _) =
            render_tree(&ctx, &session_id, &reports, &mut selected, None, vec![]);
        assert_eq!(text_rects(&stepped_back, "main.tf").len(), 0);
        assert_eq!(text_rects(&stepped_back, "aks").len(), 1);
    }

    #[test]
    fn clicking_file_link_opens_current_or_background_tab() {
        let ctx = Context::default();
        theme::configure(&ctx);
        let session_id = SessionId::parse("sess-open").unwrap();
        let reports = vec![sample_report(
            "sub/aafc/rg/aks/main.tf",
            FileChangeKind::Modified,
            ReviewStatus::Pending,
            5,
            2,
        )];
        let mut selected = HashMap::new();
        let (initial, _, _) = render_tree(&ctx, &session_id, &reports, &mut selected, None, vec![]);
        let file_center = text_rects(&initial, "main.tf")[0].center();
        let expected_route = TeamyGitRoute::review_file(
            session_id.clone(),
            RepoRelativePath::parse("sub/aafc/rg/aks/main.tf").unwrap(),
        );
        let (_, nav_current, _) = render_tree(
            &ctx,
            &session_id,
            &reports,
            &mut selected,
            None,
            click_at(file_center, Modifiers::NONE),
        );
        assert_eq!(
            nav_current,
            Some(ShellTabOpen::Current(expected_route.clone()))
        );
        let (_, nav_bg, _) = render_tree(
            &ctx,
            &session_id,
            &reports,
            &mut selected,
            None,
            click_at(file_center, Modifiers::CTRL),
        );
        assert_eq!(nav_bg, Some(ShellTabOpen::Background(expected_route)));
    }

    #[test]
    fn search_reveals_ancestor_context_without_mutating_saved_expansion() {
        let ctx = Context::default();
        theme::configure(&ctx);
        let session_id = SessionId::parse("sess-search").unwrap();
        let reports = vec![
            sample_report(
                "crates/ui_shell/src/portal_shell.rs",
                FileChangeKind::Modified,
                ReviewStatus::Pending,
                4,
                1,
            ),
            sample_report(
                "crates/ui_shell/src/other/unrelated.rs",
                FileChangeKind::Added,
                ReviewStatus::Pending,
                3,
                0,
            ),
        ];
        let mut selected = HashMap::new();
        let table_id = Id::new(FOLDER_TREE_TABLE_ID);

        // Collapse root so nothing nested is expanded in persisted state.
        ReflectedTableTreeState::save(
            &ctx,
            table_id,
            &ReflectedTableTreeState {
                initialized: true,
                expanded: HashSet::new(),
            },
        );
        let (collapsed, _, _) =
            render_tree(&ctx, &session_id, &reports, &mut selected, None, vec![]);
        assert_eq!(text_rects(&collapsed, "unrelated.rs").len(), 0);

        // Searching for "unrelated" reveals ancestor context rows while keeping persisted expansion empty.
        let (filtered, _, _) = render_tree(
            &ctx,
            &session_id,
            &reports,
            &mut selected,
            Some("unrelated"),
            vec![],
        );
        let filtered_texts = all_texts(&filtered);
        assert!(
            filtered_texts.iter().any(|t| t == "crates/ui_shell/src"),
            "{filtered_texts:?}"
        );
        assert!(
            filtered_texts.iter().any(|t| t == "other"),
            "{filtered_texts:?}"
        );
        assert!(
            filtered_texts.iter().any(|t| t == "unrelated.rs"),
            "{filtered_texts:?}"
        );
        assert!(
            !filtered_texts.iter().any(|t| t == "portal_shell.rs"),
            "{filtered_texts:?}"
        );
        assert!(
            ReflectedTableTreeState::load(&ctx, table_id)
                .expanded
                .is_empty()
        );
    }

    #[test]
    fn manage_columns_applies_custom_presentations() {
        let ctx = Context::default();
        theme::configure(&ctx);
        let session_id = SessionId::parse("sess-cols").unwrap();
        let reports = vec![sample_report(
            "crates/ui_shell/src/portal_shell.rs",
            FileChangeKind::Modified,
            ReviewStatus::Pending,
            1,
            1,
        )];
        let mut selected = HashMap::new();
        let table_id = Id::new(FOLDER_TREE_TABLE_ID);

        let (initial, _, _) = render_tree(&ctx, &session_id, &reports, &mut selected, None, vec![]);
        assert_eq!(text_rects(&initial, "Columns · 5/7").len(), 1);
        assert_eq!(text_rects(&initial, "portal_shell.rs").len(), 1);

        let pref = |key: &str, visible: bool, presentation: ReflectedValuePresentation| {
            ReflectedTableColumnPreference {
                key: key.to_owned(),
                visible,
                presentation,
            }
        };
        ReflectedTableColumnsState::save(
            &ctx,
            table_id,
            &ReflectedTableColumnsState {
                columns: vec![
                    pref(
                        "name",
                        true,
                        ReflectedValuePresentation::Custom(
                            TeamyGitTableSemantics::PATH_PARENT_AND_NAME.to_owned(),
                        ),
                    ),
                    pref("change", false, ReflectedValuePresentation::Auto),
                    pref("review_state", true, ReflectedValuePresentation::Auto),
                    pref("added_lines", true, ReflectedValuePresentation::Auto),
                    pref("removed_lines", true, ReflectedValuePresentation::Auto),
                    pref(
                        "diff_stat",
                        true,
                        ReflectedValuePresentation::Custom(
                            TeamyGitTableSemantics::DIFF_TOTAL_LINES.to_owned(),
                        ),
                    ),
                    pref("detail", false, ReflectedValuePresentation::Auto),
                ],
            },
        );
        let (updated, _, _) = render_tree(&ctx, &session_id, &reports, &mut selected, None, vec![]);
        assert_eq!(text_rects(&updated, "Change ↕").len(), 0);
        assert_eq!(text_rects(&updated, "Diff stat ↕").len(), 1);
        assert_eq!(text_rects(&updated, "src/portal_shell.rs").len(), 1);
        assert_eq!(text_rects(&updated, "crates/ui_shell/src").len(), 1);
        assert!(
            !text_rects(&updated, "2 lines").is_empty(),
            "Diff stat should render custom Total lines presentation: {:?}",
            all_texts(&updated)
        );
    }

    #[test]
    fn row_object_inspector_renders_tabs_and_persists_format() {
        let ctx = Context::default();
        theme::configure(&ctx);
        let session_id = SessionId::parse("sess-inspect").unwrap();
        let reports = vec![sample_report(
            "crates/ui_shell/src/portal_shell.rs",
            FileChangeKind::Modified,
            ReviewStatus::Pending,
            1,
            1,
        )];
        let mut selected = HashMap::new();
        let table_id = Id::new(FOLDER_TREE_TABLE_ID);

        let (initial, _, _) = render_tree(&ctx, &session_id, &reports, &mut selected, None, vec![]);
        let file_y = text_rects(&initial, "portal_shell.rs")[0].center().y;
        let expand_pos = text_rects(&initial, "▸")
            .into_iter()
            .find(|rect| (rect.center().y - file_y).abs() < 12.0)
            .expect("file row inspector toggle")
            .center();
        let _ = render_tree(
            &ctx,
            &session_id,
            &reports,
            &mut selected,
            None,
            click_at(expand_pos, Modifiers::NONE),
        );
        let (opened, _, _) = render_tree(&ctx, &session_id, &reports, &mut selected, None, vec![]);
        for tab in ["Summary", "Rich", "JSON"] {
            assert_eq!(
                text_rects(&opened, tab).len(),
                1,
                "missing {tab} format tab in {:?}",
                all_texts(&opened)
            );
        }

        let json_tab = text_rects(&opened, "JSON")[0].center();
        let _ = render_tree(
            &ctx,
            &session_id,
            &reports,
            &mut selected,
            None,
            click_at(json_tab, Modifiers::NONE),
        );
        let _ = render_tree(&ctx, &session_id, &reports, &mut selected, None, vec![]);
        ctx.data_mut(|data| {
            data.remove::<Option<ReflectedObjectFormat>>(Id::new((
                "reflected-object-format-cache-v1",
                table_id,
            )));
        });
        assert_eq!(
            ReflectedObjectInspector::load_format(&ctx, table_id, true),
            ReflectedObjectFormat::Json
        );
    }

    #[test]
    fn clicking_file_review_state_queues_status_toggle() {
        let ctx = Context::default();
        theme::configure(&ctx);
        let session_id = SessionId::parse("sess-status").unwrap();
        let reports = vec![sample_report(
            "crates/ui_shell/src/portal_shell.rs",
            FileChangeKind::Modified,
            ReviewStatus::Pending,
            4,
            1,
        )];
        let mut selected = HashMap::new();
        let (initial, _, _) = render_tree(&ctx, &session_id, &reports, &mut selected, None, vec![]);
        let file_y = text_rects(&initial, "portal_shell.rs")[0].center().y;
        let pending_pos = text_rects(&initial, "Pending")
            .into_iter()
            .find(|rect| (rect.center().y - file_y).abs() < 12.0)
            .expect("Pending label on file row")
            .center();
        let (_, _, updates) = render_tree(
            &ctx,
            &session_id,
            &reports,
            &mut selected,
            None,
            click_at(pending_pos, Modifiers::NONE),
        );
        assert_eq!(
            updates,
            vec![(
                RepoRelativePath::parse("crates/ui_shell/src/portal_shell.rs").unwrap(),
                ReviewStatus::Reviewed
            )]
        );
    }
}
