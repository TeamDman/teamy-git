use super::ReviewIcon;
use super::teamy_git_changed_file_row::TeamyGitChangedFileRow;
use super::teamy_git_changed_file_row_details::TeamyGitChangedFileRowDetails;
use super::teamy_git_diff_stat::TeamyGitDiffStat;
use super::teamy_git_folder_node::TeamyGitFolderNode;
use super::teamy_git_folder_node::TeamyGitFolderSort;
use super::teamy_git_folder_node::TeamyGitFolderSortColumn;
use super::teamy_git_folder_tree_layout::TeamyGitFolderTreeLayout;
use super::teamy_git_route::TeamyGitRoute;
use super::teamy_git_table_semantics::TeamyGitTableSemantics;
use super::theme;
use crate::domain::FileChangeKind;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::SessionId;
use crate::operations::ChangedFileReport;
use cloud_terrastodon_ui_shell::inventory_table::show_inventory_result_count;
use cloud_terrastodon_ui_shell::portal_filter_chip::portal_filter_chip;
use cloud_terrastodon_ui_shell::portal_search::portal_search_with_id;
use cloud_terrastodon_ui_shell::reflected_object_format::ReflectedObjectFormat;
use cloud_terrastodon_ui_shell::reflected_object_inspector::ReflectedObjectInspector;
use cloud_terrastodon_ui_shell::reflected_table_column::ReflectedTableColumn;
use cloud_terrastodon_ui_shell::reflected_table_column_preference::ReflectedTableColumnPreference;
use cloud_terrastodon_ui_shell::reflected_table_columns_state::ReflectedTableColumnsState;
use cloud_terrastodon_ui_shell::reflected_value::ReflectedValue;
use cloud_terrastodon_ui_shell::reflected_value_kind::ReflectedValueKind;
use cloud_terrastodon_ui_shell::reflected_value_presentation::ReflectedValuePresentation;
use cloud_terrastodon_ui_shell::reflected_value_presentation_descriptor::ReflectedValuePresentationDescriptor;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use cloud_terrastodon_ui_shell::shell_theme_palette::ShellThemePalette;
use eframe::egui::Align;
use eframe::egui::Align2;
use eframe::egui::Button;
use eframe::egui::Checkbox;
use eframe::egui::Color32;
use eframe::egui::CursorIcon;
use eframe::egui::FontId;
use eframe::egui::Frame;
use eframe::egui::Id;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Margin;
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

const ROW_HEIGHT: f32 = 28.0;
const DETAIL_FORMAT_BAR_HEIGHT: f32 = 26.0;
const SUMMARY_DETAIL_HEIGHT: f32 = 104.0;
const COL_NAME: &str = "name";
const COL_CHANGE: &str = "change";
const COL_REVIEW_STATE: &str = "review_state";
const COL_ADDED: &str = "added_lines";
const COL_REMOVED: &str = "removed_lines";
const COL_DIFF_STAT: &str = "diff_stat";
const SKINNY_INSPECTOR_SCROLL_THRESHOLD: f32 = 360.0;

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
        row.path.as_str().to_ascii_lowercase().contains(&query)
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
    files: &'a [ChangedFileReport],
    total_files: usize,
    matching_files: usize,
    previewed_file: Option<&'a RepoRelativePath>,
    dirty: bool,
}

impl<'a> TeamyGitFolderTreeTable<'a> {
    /// Shared persistence key for both `Manage columns` and `ReflectedObjectInspector` format.
    pub(super) fn persistence_id() -> Id {
        Id::new("teamy-git-folder-tree")
    }

    fn details_expanded_storage_id(ui: &Ui, session_id: &SessionId) -> Id {
        ui.id().with((
            "teamy-git-folder-tree-details-expanded",
            session_id.as_str(),
        ))
    }

    #[must_use]
    pub(super) const fn new(
        session_id: &'a SessionId,
        files: &'a [ChangedFileReport],
        total_files: usize,
        matching_files: usize,
        previewed_file: Option<&'a RepoRelativePath>,
        dirty: bool,
    ) -> Self {
        Self {
            session_id,
            files,
            total_files,
            matching_files,
            previewed_file,
            dirty,
        }
    }

    fn column_descriptors() -> Vec<ReflectedTableColumn<()>> {
        vec![
            ReflectedTableColumn::new("File / Folder", "path")
                .with_key(COL_NAME)
                .with_presentation(ReflectedValuePresentation::Custom(
                    TeamyGitTableSemantics::PATH_FILE_NAME.to_owned(),
                )),
            ReflectedTableColumn::new("Change", "change").with_key(COL_CHANGE),
            ReflectedTableColumn::new("Review state", "review_state").with_key(COL_REVIEW_STATE),
            ReflectedTableColumn::new("Added", "added_lines").with_key(COL_ADDED),
            ReflectedTableColumn::new("Removed", "removed_lines").with_key(COL_REMOVED),
            ReflectedTableColumn::new("Diff stat", "diff_stat")
                .with_key(COL_DIFF_STAT)
                .with_presentation(ReflectedValuePresentation::Custom(
                    TeamyGitTableSemantics::DIFF_COMPACT.to_owned(),
                ))
                .hidden_by_default(),
        ]
    }

    fn column_kind(key: &str) -> ReflectedValueKind {
        match key {
            COL_ADDED | COL_REMOVED => ReflectedValueKind::Numeric,
            COL_DIFF_STAT => ReflectedValueKind::Compound,
            _ => ReflectedValueKind::Text,
        }
    }

    fn custom_presentations_for_column(key: &str) -> Vec<ReflectedValuePresentationDescriptor> {
        match key {
            COL_NAME => TeamyGitTableSemantics::path_presentations(),
            COL_DIFF_STAT => TeamyGitTableSemantics::diff_stat_presentations(),
            _ => Vec::new(),
        }
    }

    fn canonical_preferences(
        prefs: &[ReflectedTableColumnPreference],
        descriptors: &[ReflectedTableColumn<()>],
    ) -> Vec<ReflectedTableColumnPreference> {
        let mut ordered = Vec::with_capacity(descriptors.len());
        for column in descriptors {
            let key = column.key();
            let found = prefs.iter().find(|pref| pref.key == key);
            ordered.push(ReflectedTableColumnPreference {
                key: key.to_owned(),
                visible: if key == COL_NAME {
                    true
                } else {
                    found.map_or(column.default_visible, |pref| pref.visible)
                },
                presentation: found.map_or(ReflectedValuePresentation::Auto, |pref| {
                    pref.presentation.clone()
                }),
            });
        }
        ordered
    }

    fn pref_for<'p>(
        prefs: &'p [ReflectedTableColumnPreference],
        key: &str,
    ) -> Option<&'p ReflectedTableColumnPreference> {
        prefs.iter().find(|pref| pref.key == key)
    }

    fn is_visible(prefs: &[ReflectedTableColumnPreference], key: &str, default: bool) -> bool {
        Self::pref_for(prefs, key).map_or(default, |pref| pref.visible)
    }

    fn presentation_for<'p>(
        prefs: &'p [ReflectedTableColumnPreference],
        key: &str,
    ) -> &'p ReflectedValuePresentation {
        Self::pref_for(prefs, key)
            .map_or(&ReflectedValuePresentation::Auto, |pref| &pref.presentation)
    }

    /// Show the filter controls, `Manage columns` popover, single sortable column header,
    /// and recursive expanding folder rows with optional per-file `ReflectedObjectInspector`.
    pub(super) fn show(
        &self,
        ui: &mut Ui,
        root: &TeamyGitFolderNode,
        filters: &mut TeamyGitFolderTreeFilters,
        expanded: &mut HashSet<String>,
    ) -> TeamyGitFolderTreeOutcome {
        let mut outcome = TeamyGitFolderTreeOutcome::default();
        let column_prefs = self.show_filter_bar(ui, filters);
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
        let layout = TeamyGitFolderTreeLayout::for_width_with_columns(
            ui.available_width(),
            Self::is_visible(&column_prefs, COL_CHANGE, true),
            Self::is_visible(&column_prefs, COL_REVIEW_STATE, true),
            Self::is_visible(&column_prefs, COL_ADDED, true),
            Self::is_visible(&column_prefs, COL_REMOVED, true),
            Self::is_visible(&column_prefs, COL_DIFF_STAT, false),
        );
        Self::show_sortable_header(ui, &mut filters.sort, layout, &palette);

        let details_id = Self::details_expanded_storage_id(ui, self.session_id);
        let mut expanded_details = ui
            .data(|data| data.get_temp::<HashSet<String>>(details_id))
            .unwrap_or_default();
        let initial_details = expanded_details.clone();

        ScrollArea::vertical()
            .id_salt(("teamy-git-folder-tree-scroll", self.session_id.as_str()))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                self.show_level(
                    ui,
                    root,
                    0,
                    layout,
                    &column_prefs,
                    expanded,
                    &mut expanded_details,
                    &palette,
                    &mut outcome,
                );
            });

        if expanded_details != initial_details {
            ui.data_mut(|data| data.insert_temp(details_id, expanded_details));
        }
        outcome
    }

    fn show_filter_bar(
        &self,
        ui: &mut Ui,
        filters: &mut TeamyGitFolderTreeFilters,
    ) -> Vec<ReflectedTableColumnPreference> {
        let search_id = ui
            .id()
            .with(("teamy-git-folder-tree-search", self.session_id.as_str()));
        let available = ui.available_width();
        let mut resolved_prefs = Vec::new();
        let show_filter_chips = |ui: &mut Ui, filters: &mut TeamyGitFolderTreeFilters| {
            // Keep filter chip labels single-line so egui wraps whole chips onto the next row
            // instead of folding a chip vertically one character per line in narrow panes.
            ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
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
        };
        let show_trailing_chips =
            |ui: &mut Ui, filters: &mut TeamyGitFolderTreeFilters, prefs_out: &mut Vec<_>| {
                ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
                *prefs_out = Self::show_column_controls(ui);
                if filters.is_filtered() && ui.small_button("Clear").clicked() {
                    filters.search.clear();
                    filters.change = None;
                    filters.status = None;
                }
            };

        if available < 380.0 {
            let search_width = (available - 4.0).clamp(110.0, 260.0);
            portal_search_with_id(
                ui,
                search_id,
                &mut filters.search,
                "Search files, folders, or status",
                search_width,
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| show_filter_chips(ui, filters));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| show_trailing_chips(ui, filters, &mut resolved_prefs));
        } else if available < 480.0 {
            let search_width = (available - 4.0).clamp(110.0, 260.0);
            portal_search_with_id(
                ui,
                search_id,
                &mut filters.search,
                "Search files, folders, or status",
                search_width,
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                show_filter_chips(ui, filters);
                show_trailing_chips(ui, filters, &mut resolved_prefs);
            });
        } else {
            let search_width = (available - 8.0).clamp(160.0, 250.0);
            ui.horizontal_wrapped(|ui| {
                portal_search_with_id(
                    ui,
                    search_id,
                    &mut filters.search,
                    "Search files, folders, or status",
                    search_width,
                );
                show_filter_chips(ui, filters);
                show_trailing_chips(ui, filters, &mut resolved_prefs);
            });
        }
        resolved_prefs
    }

    fn show_column_controls(ui: &mut Ui) -> Vec<ReflectedTableColumnPreference> {
        let table_id = Self::persistence_id();
        let descriptors = Self::column_descriptors();
        let defaults = Self::canonical_preferences(
            &ReflectedTableColumnsState::defaults_for(&descriptors),
            &descriptors,
        );
        let saved = ReflectedTableColumnsState::load(ui.ctx(), table_id);
        let mut prefs = Self::canonical_preferences(&saved.reconcile(&descriptors), &descriptors);
        let visible_count = prefs.iter().filter(|pref| pref.visible).count();
        let total = prefs.len();
        let customized = prefs != defaults;
        let chip_label = if visible_count == total {
            if customized {
                "Columns · Custom".to_owned()
            } else {
                "Columns".to_owned()
            }
        } else {
            format!("Columns · {visible_count}/{total}")
        };

        let mut changed = false;
        let mut reset_requested = false;
        ui.push_id(table_id.with("manage-columns"), |ui| {
            portal_filter_chip(ui, chip_label, |ui| {
                ui.set_min_width(340.0);
                ui.horizontal(|ui| {
                    ui.strong("Manage columns");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(customized, Button::new("Reset").small())
                            .on_hover_text("Restore default visibility and formats")
                            .clicked()
                        {
                            reset_requested = true;
                        }
                        if visible_count < total
                            && ui
                                .small_button("Show all")
                                .on_hover_text("Make every secondary column visible")
                                .clicked()
                        {
                            for pref in &mut prefs {
                                pref.visible = true;
                            }
                            changed = true;
                        }
                    });
                });
                ui.weak("Toggle secondary columns and pick display formats. File / Folder stays pinned on the left.");
                ui.separator();

                Self::show_column_control_rows(ui, &descriptors, &mut prefs, &mut changed);
            });
        });

        if reset_requested {
            ReflectedTableColumnsState::reset(ui.ctx(), table_id);
            return defaults;
        }
        if changed {
            ReflectedTableColumnsState::save(
                ui.ctx(),
                table_id,
                &ReflectedTableColumnsState {
                    columns: prefs.clone(),
                },
            );
        }
        prefs
    }

    fn show_column_control_rows(
        ui: &mut Ui,
        descriptors: &[ReflectedTableColumn<()>],
        prefs: &mut [ReflectedTableColumnPreference],
        changed: &mut bool,
    ) {
        for (pref, column) in prefs.iter_mut().zip(descriptors) {
            let key = column.key();
            let kind = Self::column_kind(key);
            let custom = Self::custom_presentations_for_column(key);
            ui.push_id(("tree-col-row", key), |ui| {
                ui.horizontal(|ui| {
                    let is_primary = key == COL_NAME;
                    let mut visible = if is_primary { true } else { pref.visible };
                    let check = ui
                        .add_enabled(
                            !is_primary,
                            Checkbox::new(&mut visible, column.label.as_ref()),
                        )
                        .on_disabled_hover_text(
                            "Primary tree column stays visible and anchored on the left",
                        )
                        .on_hover_text("Show or hide this column");
                    if !is_primary && check.changed() {
                        pref.visible = visible;
                        *changed = true;
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let options = ReflectedValuePresentation::options_with_custom(
                            kind,
                            &column.default_presentation,
                            &custom,
                        );
                        let selected_text = pref
                            .presentation
                            .selected_label_with_custom(&column.default_presentation, &custom);
                        ui.push_id(("tree-col-format", key), |ui| {
                            ui.menu_button(selected_text, |ui| {
                                for option in options {
                                    let label = option.selected_label_with_custom(
                                        &column.default_presentation,
                                        &custom,
                                    );
                                    if ui
                                        .selectable_value(&mut pref.presentation, option, label)
                                        .changed()
                                    {
                                        *changed = true;
                                        ui.close();
                                    }
                                }
                            });
                        });
                    });
                });
            });
        }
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
                .shrink2(vec2(TeamyGitFolderTreeLayout::CELL_PAD_X, 2.0));
        inner.min.x = (inner.min.x + left_indent).min(inner.max.x);
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.shrink_clip_rect(inner);
        child.spacing_mut().item_spacing.x = TeamyGitFolderTreeLayout::TREE_ITEM_GAP;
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
        layout: TeamyGitFolderTreeLayout,
        palette: &ShellThemePalette,
    ) {
        let stroke = Stroke::new(1.0, palette.line_color());
        let base_x = name_col_left
            + TeamyGitFolderTreeLayout::CELL_PAD_X
            + TeamyGitFolderTreeLayout::CHEVRON_WIDTH * 0.5;
        for level in 0..depth {
            let guide_x = (base_x + level as f32 * layout.indent_step).round();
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
        layout: TeamyGitFolderTreeLayout,
        palette: &ShellThemePalette,
    ) {
        let (rect, _) = ui.allocate_exact_size(vec2(layout.total_width, 28.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, 0.0, palette.subtle_card_color());
        ui.painter().line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(1.0, palette.line_color()),
        );
        let mut x = rect.left();
        let columns = [
            (
                Some(layout.name_width),
                "File / Folder",
                TeamyGitFolderSortColumn::Name,
            ),
            (
                layout.change_width,
                "Change",
                TeamyGitFolderSortColumn::Change,
            ),
            (
                layout.state_width,
                "Review state",
                TeamyGitFolderSortColumn::ReviewState,
            ),
            (layout.added_width, "Added", TeamyGitFolderSortColumn::Added),
            (
                layout.removed_width,
                "Removed",
                TeamyGitFolderSortColumn::Removed,
            ),
            (
                layout.diff_stat_width,
                "Diff stat",
                TeamyGitFolderSortColumn::DiffStat,
            ),
        ];
        for (col_w, label, col_kind) in columns {
            let Some(col_w) = col_w else {
                continue;
            };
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
        reason = "Recursive tree level carries layout plan, column preferences, nesting depth, expansion sets, palette, and outcome"
    )]
    fn show_level(
        &self,
        ui: &mut Ui,
        node: &TeamyGitFolderNode,
        depth: usize,
        layout: TeamyGitFolderTreeLayout,
        column_prefs: &[ReflectedTableColumnPreference],
        expanded: &mut HashSet<String>,
        expanded_details: &mut HashSet<String>,
        palette: &ShellThemePalette,
        outcome: &mut TeamyGitFolderTreeOutcome,
    ) {
        for folder in &node.subfolders {
            let is_expanded = expanded.contains(&folder.full_path);
            let toggled = self.show_folder_row(
                ui,
                folder,
                depth,
                is_expanded,
                layout,
                column_prefs,
                palette,
            );
            if toggled {
                if is_expanded {
                    expanded.remove(&folder.full_path);
                } else {
                    expanded.insert(folder.full_path.clone());
                }
            }
            if expanded.contains(&folder.full_path) {
                self.show_level(
                    ui,
                    folder,
                    depth + 1,
                    layout,
                    column_prefs,
                    expanded,
                    expanded_details,
                    palette,
                    outcome,
                );
            }
        }
        for file in &node.files {
            self.show_file_row(
                ui,
                file,
                depth,
                layout,
                column_prefs,
                expanded_details,
                palette,
                outcome,
            );
        }
    }

    fn paint_chevron(ui: &mut Ui, expanded: bool, color: Color32) {
        let (rect, _) = ui.allocate_exact_size(
            vec2(
                TeamyGitFolderTreeLayout::CHEVRON_WIDTH,
                TeamyGitFolderTreeLayout::CHEVRON_WIDTH,
            ),
            Sense::hover(),
        );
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
        presentation: &ReflectedValuePresentation,
        active: Color32,
        muted: Color32,
    ) -> (String, Color32) {
        match presentation {
            ReflectedValuePresentation::Json => {
                (count.to_string(), if count > 0 { active } else { muted })
            }
            ReflectedValuePresentation::Compact => {
                if count > 0 {
                    let formatted = ReflectedValuePresentation::format_compact_i128(
                        i128::try_from(count).unwrap_or(i128::MAX),
                    );
                    (format!("{prefix}{formatted}"), active)
                } else {
                    ("0".to_owned(), muted)
                }
            }
            _ => {
                if count > 0 {
                    (format!("{prefix}{count}"), active)
                } else {
                    ("0".to_owned(), muted)
                }
            }
        }
    }

    fn format_diff_stat(
        stat: TeamyGitDiffStat,
        presentation: &ReflectedValuePresentation,
    ) -> String {
        match presentation {
            ReflectedValuePresentation::Custom(id) => {
                TeamyGitTableSemantics::format_diff_stat(stat, id)
                    .unwrap_or_else(|| stat.compact_label())
            }
            ReflectedValuePresentation::Json => ReflectedValue::new(&stat).redacted_json_compact(),
            ReflectedValuePresentation::Full => {
                format!("+{} added, −{} removed", stat.added, stat.removed)
            }
            _ => stat.compact_label(),
        }
    }

    fn format_file_label(
        row: &TeamyGitChangedFileRow,
        presentation: &ReflectedValuePresentation,
    ) -> String {
        match presentation {
            ReflectedValuePresentation::Custom(id) => {
                TeamyGitTableSemantics::format_path(&row.path, id)
                    .unwrap_or_else(|| row.file.clone())
            }
            ReflectedValuePresentation::Full => row.path.as_str().to_owned(),
            ReflectedValuePresentation::Json => {
                ReflectedValue::new(&row.path).redacted_json_compact()
            }
            _ => row.file.clone(),
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Folder tree depths are small integers converted to egui points"
    )]
    #[expect(
        clippy::too_many_arguments,
        reason = "Folder row rendering takes node, depth, expansion state, layout, column preferences, and theme palette"
    )]
    fn show_folder_row(
        &self,
        ui: &mut Ui,
        folder: &TeamyGitFolderNode,
        depth: usize,
        is_expanded: bool,
        layout: TeamyGitFolderTreeLayout,
        column_prefs: &[ReflectedTableColumnPreference],
        palette: &ShellThemePalette,
    ) -> bool {
        let (rect, _) =
            ui.allocate_exact_size(vec2(layout.total_width, ROW_HEIGHT), Sense::hover());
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
        Self::paint_tree_guides(ui, rect, x, depth, layout, palette);
        Self::draw_cell_indented(
            ui,
            rect,
            &mut x,
            layout.name_width,
            depth as f32 * layout.indent_step,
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
        Self::show_folder_secondary_cells(
            ui,
            rect,
            &mut x,
            folder,
            all_reviewed,
            layout,
            column_prefs,
            palette,
        );

        response.clicked()
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "Folder secondary cells share the row rect cursor, rolled-up folder node, layout, column prefs, and palette"
    )]
    fn show_folder_secondary_cells(
        ui: &mut Ui,
        rect: Rect,
        x: &mut f32,
        folder: &TeamyGitFolderNode,
        all_reviewed: bool,
        layout: TeamyGitFolderTreeLayout,
        column_prefs: &[ReflectedTableColumnPreference],
        palette: &ShellThemePalette,
    ) {
        if let Some(change_w) = layout.change_width {
            Self::draw_cell(ui, rect, x, change_w, |ui| {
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
        }
        if let Some(state_w) = layout.state_width {
            Self::draw_cell(ui, rect, x, state_w, |ui| {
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
        }
        if let Some(added_w) = layout.added_width {
            let (add_text, add_color) = Self::format_delta(
                folder.added_lines,
                "+",
                Self::presentation_for(column_prefs, COL_ADDED),
                palette.added_color(),
                palette.muted_color(),
            );
            Self::draw_line_count_cell(ui, rect, x, added_w, add_text, add_color, false);
        }
        if let Some(removed_w) = layout.removed_width {
            let (rem_text, rem_color) = Self::format_delta(
                folder.removed_lines,
                "−",
                Self::presentation_for(column_prefs, COL_REMOVED),
                palette.removed_color(),
                palette.muted_color(),
            );
            Self::draw_line_count_cell(ui, rect, x, removed_w, rem_text, rem_color, false);
        }
        if let Some(diff_stat_w) = layout.diff_stat_width {
            let stat = TeamyGitDiffStat::new(folder.added_lines, folder.removed_lines);
            let label =
                Self::format_diff_stat(stat, Self::presentation_for(column_prefs, COL_DIFF_STAT));
            Self::draw_line_count_cell(
                ui,
                rect,
                x,
                diff_stat_w,
                label,
                palette.muted_color(),
                false,
            );
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Folder tree depths are small integers converted to egui points"
    )]
    #[expect(
        clippy::too_many_arguments,
        reason = "File row rendering takes row, depth, layout, column preferences, expansion state, palette, and outcome"
    )]
    fn show_file_row(
        &self,
        ui: &mut Ui,
        row: &TeamyGitChangedFileRow,
        depth: usize,
        layout: TeamyGitFolderTreeLayout,
        column_prefs: &[ReflectedTableColumnPreference],
        expanded_details: &mut HashSet<String>,
        palette: &ShellThemePalette,
        outcome: &mut TeamyGitFolderTreeOutcome,
    ) {
        let (rect, _) =
            ui.allocate_exact_size(vec2(layout.total_width, ROW_HEIGHT), Sense::hover());
        let is_previewed = self
            .previewed_file
            .is_some_and(|preview| preview == &row.path);
        let is_expanded = expanded_details.contains(row.path.as_str());
        let row_hovered = ui.rect_contains_pointer(rect);
        if is_previewed {
            ui.painter()
                .rect_filled(rect, 0.0, palette.selected_color());
        } else if row_hovered || is_expanded {
            ui.painter().rect_filled(rect, 0.0, palette.hover_color());
        }
        if row_hovered {
            outcome.hovered_file = Some(row.path.clone());
        }

        let mut x = rect.left();
        let name_col_left = x;
        Self::paint_tree_guides(ui, rect, name_col_left, depth, layout, palette);
        let mut toggle_details = false;
        let is_skinny = layout.total_width < 380.0;
        let slot_width = (layout.chevron_slot - TeamyGitFolderTreeLayout::TREE_ITEM_GAP).max(10.0);
        Self::draw_cell_indented(
            ui,
            rect,
            &mut x,
            layout.name_width,
            depth as f32 * layout.indent_step,
            |ui| {
                if !is_skinny || row_hovered || is_expanded {
                    let glyph = if is_expanded { "▾" } else { "▸" };
                    let tip = if is_expanded {
                        "Hide file details"
                    } else {
                        "Inspect file details"
                    };
                    let (btn_rect, btn) =
                        ui.allocate_exact_size(vec2(slot_width, 18.0), Sense::click());
                    let color = if is_expanded || btn.hovered() {
                        palette.accent_color()
                    } else {
                        palette.muted_color()
                    };
                    ui.painter().text(
                        btn_rect.center(),
                        Align2::CENTER_CENTER,
                        glyph,
                        FontId::proportional(11.0),
                        color,
                    );
                    if btn
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(tip)
                        .clicked()
                    {
                        toggle_details = true;
                    }
                } else {
                    let _ = ui.allocate_exact_size(vec2(slot_width, 18.0), Sense::hover());
                }
                self.show_file_link_cell(
                    ui,
                    row,
                    layout,
                    column_prefs,
                    is_expanded,
                    &mut toggle_details,
                    palette,
                    outcome,
                );
            },
        );
        self.show_file_secondary_cells(
            ui,
            rect,
            &mut x,
            row,
            layout,
            column_prefs,
            palette,
            outcome,
        );

        if toggle_details {
            if is_expanded {
                expanded_details.remove(row.path.as_str());
            } else {
                expanded_details.insert(row.path.as_str().to_owned());
            }
        }
        if expanded_details.contains(row.path.as_str()) {
            self.show_file_details_panel(ui, row, depth, layout, name_col_left, palette, outcome);
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "File secondary cells share the row rect cursor, file row, layout, column prefs, palette, and outcome"
    )]
    fn show_file_secondary_cells(
        &self,
        ui: &mut Ui,
        rect: Rect,
        x: &mut f32,
        row: &TeamyGitChangedFileRow,
        layout: TeamyGitFolderTreeLayout,
        column_prefs: &[ReflectedTableColumnPreference],
        palette: &ShellThemePalette,
        outcome: &mut TeamyGitFolderTreeOutcome,
    ) {
        if let Some(change_w) = layout.change_width {
            let change_pres = Self::presentation_for(column_prefs, COL_CHANGE);
            Self::draw_cell(ui, rect, x, change_w, |ui| {
                if *change_pres == ReflectedValuePresentation::Json {
                    let text = ReflectedValue::new(&row.change).redacted_json_compact();
                    ui.label(RichText::new(text).font(FontId::monospace(12.0)));
                } else {
                    let (marker, color) =
                        TeamyGitChangedFileRow::marker_for_label(&row.change, palette);
                    ui.label(
                        RichText::new(marker)
                            .font(FontId::monospace(12.5))
                            .strong()
                            .color(color),
                    );
                    ui.label(RichText::new(&row.change).color(color));
                }
            });
        }
        if let Some(state_w) = layout.state_width {
            let state_pres = Self::presentation_for(column_prefs, COL_REVIEW_STATE);
            Self::draw_cell(ui, rect, x, state_w, |ui| {
                let (label, color, next_status) = if *state_pres == ReflectedValuePresentation::Json
                {
                    let json = ReflectedValue::new(&row.review_state).redacted_json_compact();
                    let next = if row.is_reviewed() {
                        ReviewStatus::Pending
                    } else {
                        ReviewStatus::Reviewed
                    };
                    (json, palette.muted_color(), next)
                } else if row.is_reviewed() {
                    (
                        "✓ Reviewed".to_owned(),
                        palette.added_color(),
                        ReviewStatus::Pending,
                    )
                } else {
                    (
                        "Pending".to_owned(),
                        palette.muted_color(),
                        ReviewStatus::Reviewed,
                    )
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
                if response.clicked() {
                    outcome.status_updates.push((row.path.clone(), next_status));
                }
            });
        }
        if let Some(added_w) = layout.added_width {
            let (add_text, add_color) = Self::format_delta(
                row.added_lines,
                "+",
                Self::presentation_for(column_prefs, COL_ADDED),
                palette.added_color(),
                palette.muted_color(),
            );
            Self::draw_line_count_cell(ui, rect, x, added_w, add_text, add_color, true);
        }
        if let Some(removed_w) = layout.removed_width {
            let (rem_text, rem_color) = Self::format_delta(
                row.removed_lines,
                "−",
                Self::presentation_for(column_prefs, COL_REMOVED),
                palette.removed_color(),
                palette.muted_color(),
            );
            Self::draw_line_count_cell(ui, rect, x, removed_w, rem_text, rem_color, true);
        }
        if let Some(diff_stat_w) = layout.diff_stat_width {
            let label = Self::format_diff_stat(
                row.diff_stat,
                Self::presentation_for(column_prefs, COL_DIFF_STAT),
            );
            let color = if row.diff_stat.total() > 0 {
                palette.text_color()
            } else {
                palette.muted_color()
            };
            Self::draw_line_count_cell(ui, rect, x, diff_stat_w, label, color, true);
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Folder tree depths are small integers converted to egui points"
    )]
    #[expect(
        clippy::too_many_arguments,
        reason = "Expanded file details panel needs row, nesting depth, layout, guide anchor, palette, and outcome"
    )]
    fn show_file_details_panel(
        &self,
        ui: &mut Ui,
        row: &TeamyGitChangedFileRow,
        depth: usize,
        layout: TeamyGitFolderTreeLayout,
        name_col_left: f32,
        palette: &ShellThemePalette,
        outcome: &mut TeamyGitFolderTreeOutcome,
    ) {
        let report = self.files.iter().find(|file| file.path == row.path);
        let inspectable = report.map_or_else(|| ReflectedValue::new(row), ReflectedValue::new);
        let has_summary = report.is_some();
        let table_id = Self::persistence_id();
        let inspector_id = ui.id().with((
            "teamy-git-folder-tree-inspector",
            self.session_id.as_str(),
            row.path.as_str(),
        ));
        let format = ReflectedObjectInspector::load_format(ui.ctx(), table_id, has_summary);
        let inner_height = if has_summary && format == ReflectedObjectFormat::Summary {
            SUMMARY_DETAIL_HEIGHT
        } else {
            ReflectedObjectInspector::estimated_height(ui.ctx(), inspector_id, inspectable, format)
        };
        let panel_height = inner_height + DETAIL_FORMAT_BAR_HEIGHT + 12.0;
        let (outer_rect, _) =
            ui.allocate_exact_size(vec2(layout.total_width, panel_height), Sense::hover());
        ui.painter()
            .rect_filled(outer_rect, 0.0, palette.subtle_card_color());
        Self::paint_tree_guides(ui, outer_rect, name_col_left, depth, layout, palette);
        ui.painter().line_segment(
            [outer_rect.left_bottom(), outer_rect.right_bottom()],
            Stroke::new(1.0, palette.line_color()),
        );

        let indent = (depth as f32 * layout.indent_step + layout.chevron_slot)
            .min((layout.total_width - 140.0).max(TeamyGitFolderTreeLayout::CELL_PAD_X));
        let inner_rect = Rect::from_min_max(
            pos2(
                (outer_rect.left() + TeamyGitFolderTreeLayout::CELL_PAD_X + indent)
                    .min(outer_rect.right()),
                outer_rect.top(),
            ),
            outer_rect.right_bottom(),
        );
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(("tree-file-detail-card", row.path.as_str()))
                .max_rect(inner_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        child.shrink_clip_rect(inner_rect);
        Frame::new()
            .inner_margin(Margin::symmetric(8, 6))
            .show(&mut child, |ui| {
                let active_format = ReflectedObjectInspector::show_format_bar(
                    ui,
                    table_id,
                    has_summary,
                    inspectable,
                );
                if has_summary
                    && active_format == ReflectedObjectFormat::Summary
                    && let Some(file) = report
                {
                    let mut details = TeamyGitChangedFileRowDetails::new(
                        self.session_id.clone(),
                        self.files,
                        self.dirty,
                    );
                    if let Some(open) =
                        details.show_file_summary(ui, file, &row.change, &row.detail, inner_height)
                    {
                        outcome.navigation = Some(open);
                    }
                    outcome.status_updates.extend(details.status_updates);
                } else if layout.total_width < SKINNY_INSPECTOR_SCROLL_THRESHOLD {
                    ScrollArea::horizontal()
                        .id_salt(("tree-inspector-hscroll", row.path.as_str()))
                        .show(ui, |ui| {
                            ui.set_min_width(320.0);
                            ReflectedObjectInspector::show_body(
                                ui,
                                inspector_id,
                                inspectable,
                                active_format,
                                inner_height,
                            );
                        });
                } else {
                    ReflectedObjectInspector::show_body(
                        ui,
                        inspector_id,
                        inspectable,
                        active_format,
                        inner_height,
                    );
                }
            });
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "File link cell needs row, layout, column preferences, detail toggle flag, palette, and outcome"
    )]
    fn show_file_link_cell(
        &self,
        ui: &mut Ui,
        row: &TeamyGitChangedFileRow,
        layout: TeamyGitFolderTreeLayout,
        column_prefs: &[ReflectedTableColumnPreference],
        is_expanded: bool,
        toggle_details: &mut bool,
        palette: &ShellThemePalette,
        outcome: &mut TeamyGitFolderTreeOutcome,
    ) {
        let cell_rect = ui.available_rect_before_wrap();
        let show_compact_change = layout.change_width.is_none() && cell_rect.width() >= 90.0;
        let show_compact_reviewed =
            show_compact_change && layout.state_width.is_none() && row.is_reviewed();
        let badge_width = if show_compact_reviewed {
            32.0
        } else if show_compact_change {
            16.0
        } else {
            0.0
        };
        let name_rect = Rect::from_min_max(
            cell_rect.min,
            pos2(
                (cell_rect.max.x - badge_width).max(cell_rect.min.x),
                cell_rect.max.y,
            ),
        );
        let mut name_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(name_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        name_ui.shrink_clip_rect(name_rect);
        name_ui.spacing_mut().item_spacing.x = TeamyGitFolderTreeLayout::TREE_ITEM_GAP;
        name_ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);

        let icon_color = if row.is_reviewed() {
            palette.muted_color()
        } else {
            palette.text_color()
        };
        ReviewIcon::File.inline(&mut name_ui, 14.0, icon_color);
        let display_name =
            Self::format_file_label(row, Self::presentation_for(column_prefs, COL_NAME));
        let link_text = if row.is_reviewed() {
            RichText::new(display_name).color(palette.muted_color())
        } else {
            RichText::new(display_name)
        };
        let tooltip = if layout.has_hidden_metadata() {
            let summary = format!(
                "{} · {} · +{} −{}",
                row.change, row.review_state, row.added_lines, row.removed_lines
            );
            if row.detail.is_empty() {
                format!("{}\n{summary}", row.path)
            } else {
                format!("{}\n{summary}\n{}", row.path, row.detail)
            }
        } else if row.detail.is_empty() {
            row.path.as_str().to_owned()
        } else {
            format!("{}\n{}", row.path, row.detail)
        };
        let link = name_ui.link(link_text).on_hover_text(tooltip);
        if let Some(open) = ShellTabOpen::from_navigation_response(&link, || {
            TeamyGitRoute::review_file(self.session_id.clone(), row.path.clone())
        }) {
            outcome.navigation = Some(open);
        }
        link.context_menu(|ui| {
            if ui.button("Open in background tab").clicked() {
                outcome.navigation = Some(ShellTabOpen::Background(TeamyGitRoute::review_file(
                    self.session_id.clone(),
                    row.path.clone(),
                )));
                ui.close();
            }
            let detail_label = if is_expanded {
                "Hide details"
            } else {
                "Inspect details"
            };
            if ui.button(detail_label).clicked() {
                *toggle_details = true;
                ui.close();
            }
            if ui.button("Copy path").clicked() {
                ui.ctx().copy_text(row.path.as_str().to_owned());
                ui.close();
            }
        });

        if show_compact_change {
            let badge_rect =
                Rect::from_min_max(pos2(name_rect.max.x, cell_rect.min.y), cell_rect.max);
            Self::paint_compact_file_badge(ui, badge_rect, row, show_compact_reviewed, palette);
        }
    }

    fn paint_compact_file_badge(
        ui: &mut Ui,
        badge_rect: Rect,
        row: &TeamyGitChangedFileRow,
        show_compact_reviewed: bool,
        palette: &ShellThemePalette,
    ) {
        let mut badge_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(badge_rect)
                .layout(Layout::right_to_left(Align::Center)),
        );
        badge_ui.shrink_clip_rect(badge_rect);
        badge_ui.spacing_mut().item_spacing.x = 4.0;
        let (marker, color) = TeamyGitChangedFileRow::marker_for_label(&row.change, palette);
        badge_ui.add(
            Label::new(
                RichText::new(marker)
                    .font(FontId::monospace(11.5))
                    .strong()
                    .color(color),
            )
            .selectable(false),
        );
        if show_compact_reviewed {
            badge_ui.add(
                Label::new(RichText::new("✓").size(11.5).color(palette.added_color()))
                    .selectable(false),
            );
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
        let path = RepoRelativePath::parse(path).unwrap();
        let file = path.file_name().to_owned();
        let folder = path
            .as_str()
            .rsplit_once('/')
            .map_or("Root", |(d, _)| d)
            .to_owned();
        TeamyGitChangedFileRow {
            session_id: "sess-1".to_owned(),
            change: "Modified".to_owned(),
            file,
            review_state: "Pending".to_owned(),
            added_lines: 1,
            removed_lines: 1,
            diff_stat: TeamyGitDiffStat::new(1, 1),
            folder,
            detail: String::new(),
            path,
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
                            &[],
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
        let name_header_left = text_rects(&out, "File / Folder ▲")[0].left();
        let change_header_left = text_rects(&out, "Change")[0].left();
        assert!(
            name_header_left < change_header_left,
            "File / Folder ({name_header_left}) must be the leftmost primary column before Change ({change_header_left})"
        );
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
            child_file_left >= parent_left + 18.0,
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

    #[test]
    fn skinny_tree_prioritizes_file_names_over_secondary_columns() {
        let ctx = Context::default();
        theme::configure(&ctx);
        let session_id = SessionId::parse("sess-skinny").unwrap();
        let rows = vec![sample_row("crates/ui_shell/src/portal_browser_toolbar.rs")];
        let mut filters = TeamyGitFolderTreeFilters::default();
        let root = TeamyGitFolderNode::build_root(&rows, filters.sort);
        let mut expanded = HashSet::from(["crates/ui_shell/src".to_owned()]);

        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(260.0, 420.0))),
                ..RawInput::default()
            },
            |ui| {
                CentralPanel::default().show(ui, |ui| {
                    let table = TeamyGitFolderTreeTable::new(
                        &session_id,
                        &[],
                        rows.len(),
                        rows.len(),
                        None,
                        false,
                    );
                    let _ = table.show(ui, &root, &mut filters, &mut expanded);
                });
            },
        );
        out.textures_delta.clear();

        // Only File / Folder header is shown on a 260pt skinny pane; secondary columns yield space.
        assert_eq!(text_rects(&out, "File / Folder ▲").len(), 1);
        for hidden in ["Change", "Review state", "Added", "Removed", "Diff stat"] {
            assert_eq!(
                text_rects(&out, hidden).len(),
                0,
                "{hidden} should be hidden"
            );
        }

        // Filter chips must stay single-line (never fold vertically character-by-character).
        let change_chip = text_rects(&out, "Change · All");
        assert_eq!(change_chip.len(), 1);
        assert!(
            change_chip[0].height() < 24.0,
            "Filter chip must stay single-line in skinny panes: {:?}",
            change_chip[0]
        );
        let cols_chip = text_rects(&out, "Columns · 5/6");
        assert_eq!(
            cols_chip.len(),
            1,
            "Columns chip must stay visible inside skinny panes"
        );
        assert!(
            cols_chip[0].right() <= 260.0,
            "Columns chip must stay inside the 260pt pane: {:?}",
            cols_chip[0]
        );

        let all_texts: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(text) => Some(format!(
                    "{:?}@{:?}",
                    text.galley.text(),
                    text.visual_bounding_rect()
                )),
                _ => None,
            })
            .collect();
        let file_rects = text_rects(&out, "portal_browser_toolbar.rs");
        assert_eq!(
            file_rects.len(),
            1,
            "Full filename must remain readable in a 260pt skinny Change tree pane; rendered={all_texts:?}"
        );
        let badge_rects = text_rects(&out, "M");
        assert_eq!(
            badge_rects.len(),
            1,
            "Compact inline change marker missing; rendered={all_texts:?}"
        );
        assert!(
            file_rects[0].right() <= badge_rects[0].left() + 0.5,
            "Filename ({:?}) must not overlap compact change badge ({:?})",
            file_rects[0],
            badge_rects[0]
        );
        assert!(
            badge_rects[0].right() <= 260.0,
            "Compact badge must stay inside the 260pt pane: {:?}",
            badge_rects[0]
        );
    }

    #[test]
    fn manage_columns_toggles_visibility_and_applies_custom_presentations() {
        let ctx = Context::default();
        theme::configure(&ctx);
        let session_id = SessionId::parse("sess-cols").unwrap();
        let rows = vec![sample_row("crates/ui_shell/src/portal_shell.rs")];
        let mut filters = TeamyGitFolderTreeFilters::default();
        let root = TeamyGitFolderNode::build_root(&rows, filters.sort);
        let mut expanded = HashSet::from(["crates/ui_shell/src".to_owned()]);

        let draw = |events: Vec<Event>,
                    expanded: &mut HashSet<String>,
                    filters: &mut TeamyGitFolderTreeFilters| {
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960.0, 520.0))),
                    events,
                    ..RawInput::default()
                },
                |ui| {
                    CentralPanel::default().show(ui, |ui| {
                        let table = TeamyGitFolderTreeTable::new(
                            &session_id,
                            &[],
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

        let out = draw(vec![], &mut expanded, &mut filters);
        let chip_rects = text_rects(&out, "Columns · 5/6");
        assert_eq!(
            chip_rects.len(),
            1,
            "Columns chip should appear in filter bar"
        );
        let _ = draw(
            click_at(chip_rects[0].center()),
            &mut expanded,
            &mut filters,
        );
        let popup = draw(vec![], &mut expanded, &mut filters);
        assert_eq!(text_rects(&popup, "Manage columns").len(), 1);
        // Close the popover before verifying the table headers and cells below.
        let _ = draw(
            click_at(chip_rects[0].center()),
            &mut expanded,
            &mut filters,
        );

        // Toggle Change off, Diff stat on, and custom formats via persisted column state.
        let pref = |key: &str, visible: bool, presentation: ReflectedValuePresentation| {
            ReflectedTableColumnPreference {
                key: key.to_owned(),
                visible,
                presentation,
            }
        };
        ReflectedTableColumnsState::save(
            &ctx,
            TeamyGitFolderTreeTable::persistence_id(),
            &ReflectedTableColumnsState {
                columns: vec![
                    pref(
                        COL_NAME,
                        true,
                        ReflectedValuePresentation::Custom(
                            TeamyGitTableSemantics::PATH_PARENT_AND_NAME.to_owned(),
                        ),
                    ),
                    pref(COL_CHANGE, false, ReflectedValuePresentation::Auto),
                    pref(COL_REVIEW_STATE, true, ReflectedValuePresentation::Auto),
                    pref(COL_ADDED, true, ReflectedValuePresentation::Auto),
                    pref(COL_REMOVED, true, ReflectedValuePresentation::Auto),
                    pref(
                        COL_DIFF_STAT,
                        true,
                        ReflectedValuePresentation::Custom(
                            TeamyGitTableSemantics::DIFF_TOTAL_LINES.to_owned(),
                        ),
                    ),
                ],
            },
        );
        let updated = draw(vec![], &mut expanded, &mut filters);
        assert_eq!(text_rects(&updated, "Change").len(), 0);
        assert_eq!(text_rects(&updated, "Diff stat").len(), 1);
        assert_eq!(text_rects(&updated, "src/portal_shell.rs").len(), 1);
        assert_eq!(text_rects(&updated, "crates/ui_shell/src").len(), 1);
        assert!(
            !text_rects(&updated, "2 lines").is_empty(),
            "Diff stat column should render custom Total lines presentation"
        );
    }

    #[test]
    fn file_row_inspector_expands_without_cluttering_folders_and_persists_format() {
        let ctx = Context::default();
        theme::configure(&ctx);
        let session_id = SessionId::parse("sess-inspect").unwrap();
        let rows = vec![sample_row("crates/ui_shell/src/portal_shell.rs")];
        let report = ChangedFileReport {
            path: rows[0].path.clone(),
            old_path: None,
            change_kind: FileChangeKind::Modified,
            status: ReviewStatus::Pending,
            jar: None,
            base_mode: None,
            head_mode: None,
            base_blob_id: None,
            head_blob_id: None,
            text_equivalence: None,
            java_spacing: None,
            rust_formatting: false,
            added_line_count: 1,
            deletion_count: 1,
            deleted_line_count: 1,
            base_anchorable: false,
            anchorable: true,
            non_anchorable_reason: None,
        };
        let reports = [report];
        let mut filters = TeamyGitFolderTreeFilters::default();
        let root = TeamyGitFolderNode::build_root(&rows, filters.sort);
        let mut expanded = HashSet::from(["crates/ui_shell/src".to_owned()]);

        let draw = |events: Vec<Event>,
                    expanded: &mut HashSet<String>,
                    filters: &mut TeamyGitFolderTreeFilters| {
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960.0, 560.0))),
                    events,
                    ..RawInput::default()
                },
                |ui| {
                    CentralPanel::default().show(ui, |ui| {
                        let table = TeamyGitFolderTreeTable::new(
                            &session_id,
                            &reports,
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

        let before = draw(vec![], &mut expanded, &mut filters);
        // Only the file row renders an inspector disclosure glyph (folder uses painted chevron).
        let toggles = text_rects(&before, "▸");
        assert_eq!(
            toggles.len(),
            1,
            "Only file rows should show inspector toggle"
        );

        let _ = draw(click_at(toggles[0].center()), &mut expanded, &mut filters);
        let opened = draw(vec![], &mut expanded, &mut filters);
        assert_eq!(text_rects(&opened, "▾").len(), 1);
        for tab in ["Summary", "Rich", "JSON"] {
            assert_eq!(
                text_rects(&opened, tab).len(),
                1,
                "missing {tab} format tab"
            );
        }

        // Switch to JSON and verify persistence across temp-cache eviction.
        let json_tab = text_rects(&opened, "JSON")[0].center();
        let _ = draw(click_at(json_tab), &mut expanded, &mut filters);
        let _ = draw(vec![], &mut expanded, &mut filters);
        ctx.data_mut(|data| {
            data.remove::<Option<ReflectedObjectFormat>>(Id::new((
                "reflected-object-format-cache-v1",
                TeamyGitFolderTreeTable::persistence_id(),
            )));
        });
        assert_eq!(
            ReflectedObjectInspector::load_format(
                &ctx,
                TeamyGitFolderTreeTable::persistence_id(),
                true
            ),
            ReflectedObjectFormat::Json
        );
    }
}
