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
use cloud_terrastodon_ui_shell::inventory_table::show_inventory_result_count;
use cloud_terrastodon_ui_shell::portal_filter_chip::portal_filter_chip;
use cloud_terrastodon_ui_shell::portal_search::portal_search_with_id;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use cloud_terrastodon_ui_shell::shell_theme_palette::ShellThemePalette;
use eframe::egui::Align;
use eframe::egui::Color32;
use eframe::egui::CursorIcon;
use eframe::egui::FontId;
use eframe::egui::Id;
use eframe::egui::Label;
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
const CELL_PAD_X: f32 = 6.0;
const TREE_ITEM_GAP: f32 = 6.0;
const CHEVRON_WIDTH: f32 = 12.0;
const CHEVRON_SLOT: f32 = CHEVRON_WIDTH + TREE_ITEM_GAP;
const TREE_INDENT_STEP: f32 = 20.0;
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

/// Hierarchical expanding tree-table renderer for a review's changed files grouped by folder.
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

    /// Show the filter controls, single sortable column header, and recursive expanding folder rows.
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

        show_inventory_result_count(
            ui,
            ("teamy-git-folder-tree", self.session_id.as_str()),
            self.matching_files,
            self.total_files,
        );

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
                ui.spacing_mut().item_spacing.y = 0.0;
                self.show_level(ui, root, 0, available_w, expanded, &palette, &mut outcome);
            });
        outcome
    }

    fn show_filter_bar(&self, ui: &mut Ui, filters: &mut TeamyGitFolderTreeFilters) {
        let search_id = ui
            .id()
            .with(("teamy-git-folder-tree-search", self.session_id.as_str()));
        let search_width = (ui.available_width() - 8.0).clamp(160.0, 250.0);
        ui.horizontal_wrapped(|ui| {
            portal_search_with_id(
                ui,
                search_id,
                &mut filters.search,
                "Search files, folders, or status",
                search_width,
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
        Self::draw_cell_indented(ui, row_rect, x, width, 0.0, content);
    }

    fn draw_cell_indented(
        ui: &mut Ui,
        row_rect: Rect,
        x: &mut f32,
        width: f32,
        left_indent: f32,
        content: impl FnOnce(&mut Ui),
    ) {
        let mut inner =
            Rect::from_min_size(pos2(*x, row_rect.top()), vec2(width, row_rect.height()))
                .shrink2(vec2(CELL_PAD_X, 2.0));
        inner.min.x = (inner.min.x + left_indent).min(inner.max.x);
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.spacing_mut().item_spacing.x = TREE_ITEM_GAP;
        content(&mut child);
        *x += width;
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Folder tree depths are small integers converted to egui points"
    )]
    fn paint_tree_guides(
        ui: &mut Ui,
        row_rect: Rect,
        name_col_left: f32,
        depth: usize,
        palette: &ShellThemePalette,
    ) {
        let stroke = Stroke::new(1.0, palette.line_color());
        let base_x = name_col_left + CELL_PAD_X + CHEVRON_WIDTH * 0.5;
        for level in 0..depth {
            let guide_x = (base_x + level as f32 * TREE_INDENT_STEP).round();
            ui.painter().line_segment(
                [
                    pos2(guide_x, row_rect.top()),
                    pos2(guide_x, row_rect.bottom()),
                ],
                stroke,
            );
        }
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
                let response = ui
                    .add(Label::new(text).sense(Sense::click()).selectable(false))
                    .on_hover_cursor(CursorIcon::PointingHand);
                if response.clicked() {
                    sort.toggle(col_kind);
                }
            });
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "Recursive tree level carries layout width, nesting depth, expansion state, palette, and outcome"
    )]
    fn show_level(
        &self,
        ui: &mut Ui,
        node: &TeamyGitFolderNode,
        depth: usize,
        width: f32,
        expanded: &mut HashSet<String>,
        palette: &ShellThemePalette,
        outcome: &mut TeamyGitFolderTreeOutcome,
    ) {
        for folder in &node.subfolders {
            let is_expanded = expanded.contains(&folder.full_path);
            let toggled = self.show_folder_row(ui, folder, depth, is_expanded, width, palette);
            if toggled {
                if is_expanded {
                    expanded.remove(&folder.full_path);
                } else {
                    expanded.insert(folder.full_path.clone());
                }
            }
            if expanded.contains(&folder.full_path) {
                self.show_level(ui, folder, depth + 1, width, expanded, palette, outcome);
            }
        }
        for file in &node.files {
            self.show_file_row(ui, file, depth, width, palette, outcome);
        }
    }

    fn paint_chevron(ui: &mut Ui, expanded: bool, color: Color32) {
        let (rect, _) = ui.allocate_exact_size(vec2(CHEVRON_WIDTH, CHEVRON_WIDTH), Sense::hover());
        let center = rect.center();
        let points = if expanded {
            [vec2(-3.5, -1.5), vec2(0.0, 2.0), vec2(3.5, -1.5)]
        } else {
            [vec2(-1.5, -3.5), vec2(2.0, 0.0), vec2(-1.5, 3.5)]
        };
        let stroke = Stroke::new(1.5, color);
        for edge in points.windows(2) {
            ui.painter()
                .line_segment([center + edge[0], center + edge[1]], stroke);
        }
    }

    fn draw_line_count_cell(
        ui: &mut Ui,
        row_rect: Rect,
        x: &mut f32,
        width: f32,
        text: String,
        color: Color32,
        selectable: bool,
    ) {
        Self::draw_cell(ui, row_rect, x, width, |ui| {
            ui.add(
                Label::new(
                    RichText::new(text)
                        .font(FontId::monospace(12.0))
                        .color(color),
                )
                .selectable(selectable),
            );
        });
    }

    fn format_delta(
        count: usize,
        prefix: &str,
        active: Color32,
        muted: Color32,
    ) -> (String, Color32) {
        if count > 0 {
            (format!("{prefix}{count}"), active)
        } else {
            ("0".to_owned(), muted)
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Folder tree depths are small integers converted to egui points"
    )]
    fn show_folder_row(
        &self,
        ui: &mut Ui,
        folder: &TeamyGitFolderNode,
        depth: usize,
        is_expanded: bool,
        width: f32,
        palette: &ShellThemePalette,
    ) -> bool {
        let (change_w, name_w, state_w, added_w, removed_w) = Self::column_widths(width);
        let (rect, _) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::hover());
        let row_id = ui.id().with((
            "teamy-git-folder-row",
            self.session_id.as_str(),
            &folder.full_path,
        ));
        let response = ui
            .interact(rect, row_id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!(
                "{}\n{} of {} reviewed · +{} −{}",
                folder.full_path,
                folder.reviewed_count,
                folder.file_count,
                folder.added_lines,
                folder.removed_lines
            ));
        if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, palette.hover_color());
        }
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
            ui.add(
                Label::new(
                    RichText::new(files_label)
                        .size(12.0)
                        .color(palette.muted_color()),
                )
                .selectable(false),
            );
        });
        Self::paint_tree_guides(ui, rect, x, depth, palette);
        Self::draw_cell_indented(
            ui,
            rect,
            &mut x,
            name_w,
            depth as f32 * TREE_INDENT_STEP,
            |ui| {
                ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                Self::paint_chevron(ui, is_expanded, folder_tint);
                ReviewIcon::Folder.inline(ui, 15.0, folder_tint);
                ui.add(
                    Label::new(
                        RichText::new(&folder.label)
                            .strong()
                            .color(palette.text_color()),
                    )
                    .selectable(false),
                );
            },
        );
        Self::draw_cell(ui, rect, &mut x, state_w, |ui| {
            let (text, color) = if all_reviewed {
                ("✓ Reviewed".to_owned(), palette.added_color())
            } else if folder.reviewed_count > 0 {
                (
                    format!("{}/{} reviewed", folder.reviewed_count, folder.file_count),
                    palette.muted_color(),
                )
            } else {
                ("Pending".to_owned(), palette.muted_color())
            };
            ui.add(Label::new(RichText::new(text).color(color)).selectable(false));
        });
        let (add_text, add_color) = Self::format_delta(
            folder.added_lines,
            "+",
            palette.added_color(),
            palette.muted_color(),
        );
        Self::draw_line_count_cell(ui, rect, &mut x, added_w, add_text, add_color, false);
        let (rem_text, rem_color) = Self::format_delta(
            folder.removed_lines,
            "−",
            palette.removed_color(),
            palette.muted_color(),
        );
        Self::draw_line_count_cell(ui, rect, &mut x, removed_w, rem_text, rem_color, false);

        response.clicked()
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Folder tree depths are small integers converted to egui points"
    )]
    fn show_file_row(
        &self,
        ui: &mut Ui,
        row: &TeamyGitChangedFileRow,
        depth: usize,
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
        Self::paint_tree_guides(ui, rect, x, depth, palette);
        Self::draw_cell_indented(
            ui,
            rect,
            &mut x,
            name_w,
            depth as f32 * TREE_INDENT_STEP + CHEVRON_SLOT,
            |ui| {
                self.show_file_link_cell(ui, row, palette, outcome);
            },
        );
        Self::draw_cell(ui, rect, &mut x, state_w, |ui| {
            let (label, color, next_status) = if row.is_reviewed() {
                ("✓ Reviewed", palette.added_color(), ReviewStatus::Pending)
            } else {
                ("Pending", palette.muted_color(), ReviewStatus::Reviewed)
            };
            let response = ui.add_enabled(
                !self.dirty,
                Label::new(RichText::new(label).color(color))
                    .sense(Sense::click())
                    .selectable(false),
            );
            let response = if self.dirty {
                response.on_disabled_hover_text("Save or discard draft edits first.")
            } else {
                response
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Toggle reviewed state")
            };
            if response.clicked()
                && let Ok(path) = RepoRelativePath::parse(&row.path)
            {
                outcome.status_updates.push((path, next_status));
            }
        });
        let (add_text, add_color) = Self::format_delta(
            row.added_lines,
            "+",
            palette.added_color(),
            palette.muted_color(),
        );
        Self::draw_line_count_cell(ui, rect, &mut x, added_w, add_text, add_color, true);
        let (rem_text, rem_color) = Self::format_delta(
            row.removed_lines,
            "−",
            palette.removed_color(),
            palette.muted_color(),
        );
        Self::draw_line_count_cell(ui, rect, &mut x, removed_w, rem_text, rem_color, true);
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

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::CentralPanel;
    use eframe::egui::Context;
    use eframe::egui::Event;
    use eframe::egui::FullOutput;
    use eframe::egui::Modifiers;
    use eframe::egui::PointerButton;
    use eframe::egui::Pos2;
    use eframe::egui::RawInput;
    use eframe::egui::Shape;

    fn sample_row(path: &str) -> TeamyGitChangedFileRow {
        let file = path.rsplit('/').next().unwrap_or(path).to_owned();
        let folder = path.rsplit_once('/').map_or("Root", |(d, _)| d).to_owned();
        TeamyGitChangedFileRow {
            session_id: "sess-1".to_owned(),
            change: "Modified".to_owned(),
            file,
            review_state: "Pending".to_owned(),
            added_lines: 1,
            removed_lines: 1,
            folder,
            detail: String::new(),
            path: path.to_owned(),
        }
    }

    fn click_at(pos: Pos2) -> Vec<Event> {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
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

    #[test]
    fn clicking_folder_text_toggles_expansion_without_repeating_column_headers() {
        let ctx = Context::default();
        theme::configure(&ctx);
        let session_id = SessionId::parse("sess-1").unwrap();
        let rows = vec![
            sample_row("sub/aafc/rg/aks/main.tf"),
            sample_row("sub/aafc/rg/ingress/traefik.tf"),
        ];
        let mut filters = TeamyGitFolderTreeFilters::default();
        let root = TeamyGitFolderNode::build_root(&rows, filters.sort);
        let mut expanded = HashSet::from(["sub/aafc/rg".to_owned(), "sub/aafc/rg/aks".to_owned()]);

        let run = |events: Vec<Event>,
                   expanded: &mut HashSet<String>,
                   filters: &mut TeamyGitFolderTreeFilters| {
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960.0, 500.0))),
                    events,
                    ..RawInput::default()
                },
                |ui| {
                    CentralPanel::default().show(ui, |ui| {
                        let table = TeamyGitFolderTreeTable::new(
                            &session_id,
                            rows.len(),
                            rows.len(),
                            None,
                            false,
                        );
                        let _ = table.show(ui, &root, filters, expanded);
                    });
                },
            );
            out.textures_delta.clear();
            out
        };

        let out = run(vec![], &mut expanded, &mut filters);
        assert_eq!(text_rects(&out, "Change").len(), 1);
        let footer = text_rects(&out, "Showing 2 of 2 entries");
        assert_eq!(footer.len(), 1, "Footer count must dock at bottom");
        let review_chip = text_rects(&out, "Review state · All");
        assert_eq!(review_chip.len(), 1);
        assert!(
            !footer[0].intersects(review_chip[0]),
            "Footer count must never overlap filter chips"
        );
        let parent_left = text_rects(&out, "aks")[0].left();
        let child_file_left = text_rects(&out, "main.tf")[0].left();
        assert!(
            child_file_left >= parent_left + TREE_INDENT_STEP - 2.0,
            "Child file ({child_file_left}) must indent clearly inside parent folder ({parent_left})"
        );
        let pending_xs: Vec<f32> = text_rects(&out, "Pending")
            .into_iter()
            .map(|r| r.left())
            .collect();
        assert!(pending_xs.len() >= 2);
        for &x in &pending_xs[1..] {
            assert!(
                (x - pending_xs[0]).abs() < 0.5,
                "Review state column must align vertically across folders and files: {pending_xs:?}"
            );
        }

        let folder_text_center = text_rects(&out, "sub/aafc/rg")[0].center();
        let _ = run(click_at(folder_text_center), &mut expanded, &mut filters);
        assert!(!expanded.contains("sub/aafc/rg"));
        let _ = run(click_at(folder_text_center), &mut expanded, &mut filters);
        assert!(expanded.contains("sub/aafc/rg"));
    }
}
