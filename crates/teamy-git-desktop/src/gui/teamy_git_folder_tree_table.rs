use super::ReviewIcon;
use super::teamy_git_changed_file_row::TeamyGitChangedFileRow;
use super::teamy_git_folder_node::TeamyGitFolderNode;
use super::teamy_git_folder_node::TeamyGitFolderSort;
use super::teamy_git_folder_node::TeamyGitFolderSortColumn;
use super::teamy_git_route::TeamyGitRoute;
use super::theme;
use crate::domain::FileChangeKind;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::SessionId;
use cloud_terrastodon_ui_shell::portal_filter_chip::portal_filter_chip;
use cloud_terrastodon_ui_shell::portal_search::portal_search_with_id;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use cloud_terrastodon_ui_shell::shell_theme_palette::ShellThemePalette;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::FontId;
use eframe::egui::Id;
use eframe::egui::Layout;
use eframe::egui::Rect;
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::Sense;
use eframe::egui::Stroke;
use eframe::egui::TextWrapMode;
use eframe::egui::Ui;
use eframe::egui::UiBuilder;
use eframe::egui::pos2;
use eframe::egui::vec2;
use std::collections::HashSet;

const CHANGE_COL_WIDTH: f32 = 104.0;
const STATE_COL_WIDTH: f32 = 108.0;
const ADDED_COL_WIDTH: f32 = 66.0;
const REMOVED_COL_WIDTH: f32 = 72.0;
const NESTED_INDENT: f32 = 22.0;
const ROW_HEIGHT: f32 = 28.0;

/// Persistent per-session filter and sort state for the folder tree table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct TeamyGitFolderTreeFilters {
    pub search: String,
    pub change: Option<FileChangeKind>,
    pub status: Option<ReviewStatus>,
    pub sort: TeamyGitFolderSort,
}

impl TeamyGitFolderTreeFilters {
    fn storage_id(ui: &Ui, session_id: &SessionId) -> Id {
        ui.id()
            .with(("teamy-git-folder-tree-filters", session_id.as_str()))
    }

    #[must_use]
    pub(super) fn load(ui: &Ui, session_id: &SessionId) -> Self {
        let id = Self::storage_id(ui, session_id);
        ui.data(|data| data.get_temp::<Self>(id))
            .unwrap_or_default()
    }

    pub(super) fn store(self, ui: &Ui, session_id: &SessionId) {
        let id = Self::storage_id(ui, session_id);
        ui.data_mut(|data| data.insert_temp(id, self));
    }

    #[must_use]
    pub(super) fn is_filtered(&self) -> bool {
        !self.search.trim().is_empty() || self.change.is_some() || self.status.is_some()
    }

    #[must_use]
    pub(super) fn matches(&self, row: &TeamyGitChangedFileRow) -> bool {
        if let Some(kind) = self.change
            && row.change_kind() != kind
        {
            return false;
        }
        if let Some(status) = self.status {
            let want_reviewed = status == ReviewStatus::Reviewed;
            if row.is_reviewed() != want_reviewed {
                return false;
            }
        }
        let query = self.search.trim().to_ascii_lowercase();
        if query.is_empty() {
            return true;
        }
        row.path.to_ascii_lowercase().contains(&query)
            || row.change.to_ascii_lowercase().contains(&query)
            || row.review_state.to_ascii_lowercase().contains(&query)
            || row.detail.to_ascii_lowercase().contains(&query)
    }
}

/// Interactive results produced by one frame of [`TeamyGitFolderTreeTable`].
#[derive(Debug, Default)]
pub(super) struct TeamyGitFolderTreeOutcome {
    pub navigation: Option<ShellTabOpen<TeamyGitRoute>>,
    pub hovered_file: Option<RepoRelativePath>,
    pub status_updates: Vec<(RepoRelativePath, ReviewStatus)>,
}

/// Expanding tables-within-table renderer for a review's changed files grouped by folder.
#[derive(Debug)]
pub(super) struct TeamyGitFolderTreeTable<'a> {
    session_id: &'a SessionId,
    total_files: usize,
    matching_files: usize,
    previewed_file: Option<&'a RepoRelativePath>,
    dirty: bool,
}

impl<'a> TeamyGitFolderTreeTable<'a> {
    #[must_use]
    pub(super) const fn new(
        session_id: &'a SessionId,
        total_files: usize,
        matching_files: usize,
        previewed_file: Option<&'a RepoRelativePath>,
        dirty: bool,
    ) -> Self {
        Self {
            session_id,
            total_files,
            matching_files,
            previewed_file,
            dirty,
        }
    }

    /// Show the filter controls, sortable column header, and recursive expanding folder tables.
    pub(super) fn show(
        &self,
        ui: &mut Ui,
        root: &TeamyGitFolderNode,
        filters: &mut TeamyGitFolderTreeFilters,
        expanded: &mut HashSet<String>,
    ) -> TeamyGitFolderTreeOutcome {
        let mut outcome = TeamyGitFolderTreeOutcome::default();
        self.show_filter_bar(ui, filters);
        ui.add_space(6.0);

        if root.file_count == 0 {
            ui.add_space(12.0);
            ui.label(theme::secondary(if self.total_files == 0 {
                "This comparison has no changed files."
            } else {
                "No changed files match the active filters."
            }));
            return outcome;
        }

        let palette = theme::palette(ui);
        let available_w = ui.available_width().max(480.0);
        Self::show_sortable_header(ui, &mut filters.sort, available_w, &palette);

        ScrollArea::vertical()
            .id_salt(("teamy-git-folder-tree-scroll", self.session_id.as_str()))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.show_level(ui, root, expanded, &palette, &mut outcome);
            });
        outcome
    }

    fn show_filter_bar(&self, ui: &mut Ui, filters: &mut TeamyGitFolderTreeFilters) {
        let search_id = ui
            .id()
            .with(("teamy-git-folder-tree-search", self.session_id.as_str()));
        ui.horizontal_wrapped(|ui| {
            portal_search_with_id(
                ui,
                search_id,
                &mut filters.search,
                "Search files, folders, or status",
                250.0,
            );
            let change_label = filters
                .change
                .map_or("All", TeamyGitChangedFileRow::change_label);
            ui.push_id(("folder-change-filter", self.session_id.as_str()), |ui| {
                portal_filter_chip(ui, format!("Change · {change_label}"), |ui| {
                    for (value, label) in [
                        (None, "All"),
                        (Some(FileChangeKind::Added), "Added"),
                        (Some(FileChangeKind::Modified), "Modified"),
                        (Some(FileChangeKind::Renamed), "Renamed"),
                        (Some(FileChangeKind::Deleted), "Deleted"),
                    ] {
                        if ui
                            .selectable_value(&mut filters.change, value, label)
                            .clicked()
                        {
                            ui.close();
                        }
                    }
                });
            });
            let state_label = filters
                .status
                .map_or("All", TeamyGitChangedFileRow::review_state_label);
            ui.push_id(("folder-state-filter", self.session_id.as_str()), |ui| {
                portal_filter_chip(ui, format!("Review state · {state_label}"), |ui| {
                    for (value, label) in [
                        (None, "All"),
                        (Some(ReviewStatus::Pending), "Pending"),
                        (Some(ReviewStatus::Reviewed), "Reviewed"),
                    ] {
                        if ui
                            .selectable_value(&mut filters.status, value, label)
                            .clicked()
                        {
                            ui.close();
                        }
                    }
                });
            });
            if filters.is_filtered() && ui.small_button("Clear").clicked() {
                filters.search.clear();
                filters.change = None;
                filters.status = None;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    theme::secondary(format!(
                        "Showing {} of {} files",
                        self.matching_files, self.total_files
                    ))
                    .size(12.0),
                );
            });
        });
    }

    fn column_widths(total_width: f32) -> (f32, f32, f32, f32, f32) {
        let change_w = CHANGE_COL_WIDTH;
        let state_w = STATE_COL_WIDTH;
        let added_w = ADDED_COL_WIDTH;
        let removed_w = REMOVED_COL_WIDTH;
        let name_w = (total_width - change_w - state_w - added_w - removed_w).max(160.0);
        (change_w, name_w, state_w, added_w, removed_w)
    }

    fn draw_cell(
        ui: &mut Ui,
        row_rect: Rect,
        x: &mut f32,
        width: f32,
        content: impl FnOnce(&mut Ui),
    ) {
        let cell = Rect::from_min_size(pos2(*x, row_rect.top()), vec2(width, row_rect.height()));
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(cell.shrink2(vec2(6.0, 2.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        content(&mut child);
        *x += width;
    }

    fn show_sortable_header(
        ui: &mut Ui,
        sort: &mut TeamyGitFolderSort,
        width: f32,
        palette: &ShellThemePalette,
    ) {
        let (change_w, name_w, state_w, added_w, removed_w) = Self::column_widths(width);
        let (rect, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, 0.0, palette.subtle_card_color());
        ui.painter().line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(1.0, palette.line_color()),
        );
        let mut x = rect.left();
        for (col_w, label, col_kind) in [
            (change_w, "Change", TeamyGitFolderSortColumn::Change),
            (name_w, "File / Folder", TeamyGitFolderSortColumn::Name),
            (
                state_w,
                "Review state",
                TeamyGitFolderSortColumn::ReviewState,
            ),
            (added_w, "Added", TeamyGitFolderSortColumn::Added),
            (removed_w, "Removed", TeamyGitFolderSortColumn::Removed),
        ] {
            Self::draw_cell(ui, rect, &mut x, col_w, |ui| {
                let arrow = if sort.column == col_kind {
                    if sort.descending { " ▼" } else { " ▲" }
                } else {
                    ""
                };
                let text = RichText::new(format!("{label}{arrow}"))
                    .size(12.0)
                    .strong()
                    .color(if sort.column == col_kind {
                        palette.text_color()
                    } else {
                        palette.muted_color()
                    });
                if ui
                    .add(Button::new(text).frame_when_inactive(false))
                    .clicked()
                {
                    sort.toggle(col_kind);
                }
            });
        }
    }

    fn show_nested_table_header(ui: &mut Ui, width: f32, palette: &ShellThemePalette) {
        let (change_w, name_w, state_w, added_w, removed_w) = Self::column_widths(width);
        let (rect, _) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, 0.0, palette.subtle_card_color());
        ui.painter().line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(1.0, palette.line_color()),
        );
        let mut x = rect.left();
        for (col_w, label) in [
            (change_w, "Change"),
            (name_w, "Name"),
            (state_w, "Review state"),
            (added_w, "+"),
            (removed_w, "−"),
        ] {
            Self::draw_cell(ui, rect, &mut x, col_w, |ui| {
                ui.label(RichText::new(label).size(11.0).color(palette.muted_color()));
            });
        }
    }

    fn show_level(
        &self,
        ui: &mut Ui,
        node: &TeamyGitFolderNode,
        expanded: &mut HashSet<String>,
        palette: &ShellThemePalette,
        outcome: &mut TeamyGitFolderTreeOutcome,
    ) {
        let width = ui.available_width().max(420.0);
        for folder in &node.subfolders {
            let is_expanded = expanded.contains(&folder.full_path);
            let toggled = self.show_folder_row(ui, folder, is_expanded, width, palette);
            if toggled {
                if is_expanded {
                    expanded.remove(&folder.full_path);
                } else {
                    expanded.insert(folder.full_path.clone());
                }
            }
            if expanded.contains(&folder.full_path) {
                let start_y = ui.cursor().top();
                let guide_x = ui.cursor().left() + 10.0;
                ui.horizontal(|ui| {
                    ui.add_space(NESTED_INDENT);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let nested_width = ui.available_width().max(380.0);
                        Self::show_nested_table_header(ui, nested_width, palette);
                        self.show_level(ui, folder, expanded, palette, outcome);
                    });
                });
                let end_y = ui.cursor().top();
                ui.painter().line_segment(
                    [pos2(guide_x, start_y), pos2(guide_x, end_y)],
                    Stroke::new(1.0, palette.line_color()),
                );
            }
        }
        for file in &node.files {
            self.show_file_row(ui, file, width, palette, outcome);
        }
    }

    #[expect(
        clippy::unused_self,
        reason = "Keeps folder-row rendering paired with file-row rendering on the table renderer"
    )]
    fn show_folder_row(
        &self,
        ui: &mut Ui,
        folder: &TeamyGitFolderNode,
        is_expanded: bool,
        width: f32,
        palette: &ShellThemePalette,
    ) -> bool {
        let (change_w, name_w, state_w, added_w, removed_w) = Self::column_widths(width);
        let (rect, response) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::click());
        if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, palette.hover_color());
        }
        ui.painter().line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(1.0, palette.line_color()),
        );
        let all_reviewed = folder.file_count > 0 && folder.reviewed_count == folder.file_count;
        let folder_tint = if all_reviewed {
            palette.added_color()
        } else {
            palette.accent_color()
        };

        let mut x = rect.left();
        Self::draw_cell(ui, rect, &mut x, change_w, |ui| {
            let files_label = if folder.file_count == 1 {
                "1 file".to_owned()
            } else {
                format!("{} files", folder.file_count)
            };
            ui.label(
                RichText::new(files_label)
                    .size(12.0)
                    .color(palette.muted_color()),
            );
        });
        Self::draw_cell(ui, rect, &mut x, name_w, |ui| {
            ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
            let chevron = if is_expanded { "▾" } else { "▸" };
            ui.label(RichText::new(chevron).color(folder_tint).size(13.0));
            ReviewIcon::Folder.inline(ui, 15.0, folder_tint);
            ui.label(
                RichText::new(&folder.label)
                    .strong()
                    .color(palette.text_color()),
            );
        });
        Self::draw_cell(ui, rect, &mut x, state_w, |ui| {
            if all_reviewed {
                ui.label(RichText::new("✓ Reviewed").color(palette.added_color()));
            } else if folder.reviewed_count > 0 {
                ui.label(
                    RichText::new(format!(
                        "{}/{} reviewed",
                        folder.reviewed_count, folder.file_count
                    ))
                    .color(palette.muted_color()),
                );
            } else {
                ui.label(RichText::new("Pending").color(palette.muted_color()));
            }
        });
        Self::draw_cell(ui, rect, &mut x, added_w, |ui| {
            let color = if folder.added_lines > 0 {
                palette.added_color()
            } else {
                palette.muted_color()
            };
            ui.label(
                RichText::new(format!("+{}", folder.added_lines))
                    .font(FontId::monospace(12.0))
                    .color(color),
            );
        });
        Self::draw_cell(ui, rect, &mut x, removed_w, |ui| {
            let color = if folder.removed_lines > 0 {
                palette.removed_color()
            } else {
                palette.muted_color()
            };
            ui.label(
                RichText::new(format!("−{}", folder.removed_lines))
                    .font(FontId::monospace(12.0))
                    .color(color),
            );
        });

        response
            .on_hover_text(format!(
                "{}\n{} of {} reviewed · +{} −{}",
                folder.full_path,
                folder.reviewed_count,
                folder.file_count,
                folder.added_lines,
                folder.removed_lines
            ))
            .clicked()
    }

    fn show_file_row(
        &self,
        ui: &mut Ui,
        row: &TeamyGitChangedFileRow,
        width: f32,
        palette: &ShellThemePalette,
        outcome: &mut TeamyGitFolderTreeOutcome,
    ) {
        let (change_w, name_w, state_w, added_w, removed_w) = Self::column_widths(width);
        let (rect, _) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::hover());
        let is_previewed = self
            .previewed_file
            .is_some_and(|preview| preview.as_str() == row.path);
        let row_hovered = ui.rect_contains_pointer(rect);
        if is_previewed {
            ui.painter()
                .rect_filled(rect, 0.0, palette.selected_color());
        } else if row_hovered {
            ui.painter().rect_filled(rect, 0.0, palette.hover_color());
        }
        ui.painter().line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(1.0, palette.line_color()),
        );
        if row_hovered && let Ok(path) = RepoRelativePath::parse(&row.path) {
            outcome.hovered_file = Some(path);
        }

        let mut x = rect.left();
        Self::draw_cell(ui, rect, &mut x, change_w, |ui| {
            let (marker, color) = TeamyGitChangedFileRow::marker_for_label(&row.change, palette);
            ui.label(
                RichText::new(marker)
                    .font(FontId::monospace(12.5))
                    .strong()
                    .color(color),
            );
            ui.label(RichText::new(&row.change).color(color));
        });
        Self::draw_cell(ui, rect, &mut x, name_w, |ui| {
            self.show_file_link_cell(ui, row, palette, outcome);
        });
        Self::draw_cell(ui, rect, &mut x, state_w, |ui| {
            let (label, color, next_status) = if row.is_reviewed() {
                ("✓ Reviewed", palette.added_color(), ReviewStatus::Pending)
            } else {
                ("Pending", palette.muted_color(), ReviewStatus::Reviewed)
            };
            if ui
                .add_enabled(
                    !self.dirty,
                    Button::new(RichText::new(label).color(color)).frame_when_inactive(false),
                )
                .on_hover_text("Toggle reviewed state")
                .on_disabled_hover_text("Save or discard draft edits first.")
                .clicked()
                && let Ok(path) = RepoRelativePath::parse(&row.path)
            {
                outcome.status_updates.push((path, next_status));
            }
        });
        Self::draw_cell(ui, rect, &mut x, added_w, |ui| {
            let (text, color) = if row.added_lines > 0 {
                (format!("+{}", row.added_lines), palette.added_color())
            } else {
                ("0".to_owned(), palette.muted_color())
            };
            ui.label(
                RichText::new(text)
                    .font(FontId::monospace(12.0))
                    .color(color),
            );
        });
        Self::draw_cell(ui, rect, &mut x, removed_w, |ui| {
            let (text, color) = if row.removed_lines > 0 {
                (format!("−{}", row.removed_lines), palette.removed_color())
            } else {
                ("0".to_owned(), palette.muted_color())
            };
            ui.label(
                RichText::new(text)
                    .font(FontId::monospace(12.0))
                    .color(color),
            );
        });
    }

    fn show_file_link_cell(
        &self,
        ui: &mut Ui,
        row: &TeamyGitChangedFileRow,
        palette: &ShellThemePalette,
        outcome: &mut TeamyGitFolderTreeOutcome,
    ) {
        ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
        let icon_color = if row.is_reviewed() {
            palette.muted_color()
        } else {
            palette.text_color()
        };
        ReviewIcon::File.inline(ui, 14.0, icon_color);
        let link_text = if row.is_reviewed() {
            RichText::new(&row.file).color(palette.muted_color())
        } else {
            RichText::new(&row.file)
        };
        let link = ui.link(link_text).on_hover_text(if row.detail.is_empty() {
            row.path.clone()
        } else {
            format!("{}\n{}", row.path, row.detail)
        });
        if let Ok(path) = RepoRelativePath::parse(&row.path) {
            if let Some(open) = ShellTabOpen::from_navigation_response(&link, || {
                TeamyGitRoute::review_file(self.session_id.clone(), path.clone())
            }) {
                outcome.navigation = Some(open);
            }
            link.context_menu(|ui| {
                if ui.button("Open in background tab").clicked() {
                    outcome.navigation = Some(ShellTabOpen::Background(
                        TeamyGitRoute::review_file(self.session_id.clone(), path.clone()),
                    ));
                    ui.close();
                }
                if ui.button("Copy path").clicked() {
                    ui.ctx().copy_text(row.path.clone());
                    ui.close();
                }
            });
        }
    }
}
