use super::ReviewIcon;
use super::teamy_git_changed_file_row::TeamyGitChangedFileRow;
use super::teamy_git_folder_tree_row::TeamyGitFolderTreeRow;
use super::teamy_git_route::TeamyGitRoute;
use super::teamy_git_table_semantics::TeamyGitTableSemantics;
use super::theme;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::SessionId;
use crate::operations::ChangedFileReport;
use cloud_terrastodon_ui_shell::reflected_table_cell_renderer::ReflectedTableCellRenderer;
use cloud_terrastodon_ui_shell::reflected_table_column::ReflectedTableColumn;
use cloud_terrastodon_ui_shell::reflected_table_column_preference::ReflectedTableColumnPreference;
use cloud_terrastodon_ui_shell::reflected_value::ReflectedValue;
use cloud_terrastodon_ui_shell::reflected_value_presentation::ReflectedValuePresentation;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use cloud_terrastodon_ui_shell::shell_theme_palette::ShellThemePalette;
use eframe::egui::Color32;
use eframe::egui::CursorIcon;
use eframe::egui::FontId;
use eframe::egui::Label;
use eframe::egui::Rect;
use eframe::egui::RichText;
use eframe::egui::Sense;
use eframe::egui::TextWrapMode;
use eframe::egui::Ui;
use eframe::egui::vec2;

/// Stateful cell renderer for the virtualized `Change tree`
/// [`cloud_terrastodon_ui_shell::reflected_table::ReflectedTable`].
///
/// Renders folder/file icons, compressed folder labels, colored diff badges, interactive
/// `Review state` toggles, context menus, and hover-preview accent indicators while
/// delegating virtualization, guides, sorting, column management, and filtering to the
/// shared table.
#[derive(Debug)]
pub(super) struct TeamyGitFolderTreeCellRenderer<'a> {
    session_id: &'a SessionId,
    files: &'a [ChangedFileReport],
    column_prefs: Vec<ReflectedTableColumnPreference>,
    previewed_file: Option<&'a RepoRelativePath>,
    dirty: bool,
    search_active: bool,
    search_query: String,
    pub(super) toggled_folder_key: Option<String>,
    pub(super) status_updates: Vec<(RepoRelativePath, ReviewStatus)>,
}

impl<'a> TeamyGitFolderTreeCellRenderer<'a> {
    #[must_use]
    pub(super) fn new(
        session_id: &'a SessionId,
        files: &'a [ChangedFileReport],
        column_prefs: Vec<ReflectedTableColumnPreference>,
        previewed_file: Option<&'a RepoRelativePath>,
        dirty: bool,
        search_active: bool,
        search_query: String,
    ) -> Self {
        Self {
            session_id,
            files,
            column_prefs,
            previewed_file,
            dirty,
            search_active,
            search_query,
            toggled_folder_key: None,
            status_updates: Vec::new(),
        }
    }

    fn resolved_presentation<'p>(
        &'p self,
        column: &'p ReflectedTableColumn<ShellTabOpen<TeamyGitRoute>>,
    ) -> &'p ReflectedValuePresentation {
        let key = column.key();
        self.column_prefs
            .iter()
            .find(|pref| pref.key == key)
            .map_or(&ReflectedValuePresentation::Auto, |pref| &pref.presentation)
            .resolve(&column.default_presentation)
    }

    fn format_folder_label(
        row: &TeamyGitFolderTreeRow,
        presentation: &ReflectedValuePresentation,
    ) -> String {
        match presentation {
            ReflectedValuePresentation::Json => {
                ReflectedValue::new(&row.path).redacted_json_compact()
            }
            ReflectedValuePresentation::Full => row.path.as_str().to_owned(),
            ReflectedValuePresentation::Custom(id)
                if id == TeamyGitTableSemantics::PATH_FULL
                    || id == TeamyGitTableSemantics::PATH_COMPACT =>
            {
                TeamyGitTableSemantics::format_path(&row.path, id)
                    .unwrap_or_else(|| row.label.clone())
            }
            _ => row.label.clone(),
        }
    }

    fn format_file_label(
        row: &TeamyGitFolderTreeRow,
        presentation: &ReflectedValuePresentation,
    ) -> String {
        match presentation {
            ReflectedValuePresentation::Custom(id) => {
                TeamyGitTableSemantics::format_path(&row.path, id)
                    .unwrap_or_else(|| row.label.clone())
            }
            ReflectedValuePresentation::Full => row.path.as_str().to_owned(),
            ReflectedValuePresentation::Json => {
                ReflectedValue::new(&row.path).redacted_json_compact()
            }
            _ => row.label.clone(),
        }
    }

    fn format_delta(
        count: usize,
        prefix: &str,
        presentation: &ReflectedValuePresentation,
        active: Color32,
        muted: Color32,
    ) -> (String, Color32) {
        if count == 0 {
            return ("0".to_owned(), muted);
        }
        if *presentation == ReflectedValuePresentation::Compact {
            let compact = ReflectedValuePresentation::format_compact_i128(
                i128::try_from(count).unwrap_or(i128::MAX),
            );
            (format!("{prefix}{compact}"), active)
        } else {
            (format!("{prefix}{count}"), active)
        }
    }

    fn show_folder_name_cell(
        &mut self,
        ui: &mut Ui,
        row: &TeamyGitFolderTreeRow,
        presentation: &ReflectedValuePresentation,
        palette: &ShellThemePalette,
    ) {
        let is_context = self.search_active
            && !self.search_query.is_empty()
            && !row
                .path
                .as_str()
                .to_ascii_lowercase()
                .contains(&self.search_query);
        let folder_tint = if is_context {
            palette.muted_color()
        } else if row.is_reviewed() {
            palette.added_color()
        } else {
            palette.accent_color()
        };
        let label_color = if is_context {
            palette.muted_color()
        } else {
            palette.text_color()
        };
        ReviewIcon::Folder.inline(ui, 15.0, folder_tint);
        let display = Self::format_folder_label(row, presentation);
        let mut tooltip = format!(
            "{}\n{} of {} reviewed · +{} −{}",
            row.path, row.reviewed_count, row.file_count, row.added_lines, row.removed_lines
        );
        if is_context {
            tooltip.push_str("\nAncestor shown for context");
        }
        let response = ui
            .add(
                Label::new(RichText::new(display).strong().color(label_color))
                    .truncate()
                    .sense(Sense::click())
                    .selectable(false),
            )
            .on_hover_text(tooltip);
        let response = if self.search_active {
            response
        } else {
            response.on_hover_cursor(CursorIcon::PointingHand)
        };
        if !self.search_active && response.clicked() {
            self.toggled_folder_key = Some(row.id.clone());
        }
        response.context_menu(|ui| {
            if !self.dirty && row.reviewed_count < row.file_count {
                let pending_count = row.file_count.saturating_sub(row.reviewed_count);
                if ui
                    .button(format!("Mark folder reviewed ({pending_count})"))
                    .clicked()
                {
                    self.queue_folder_status(&row.path, ReviewStatus::Reviewed);
                    ui.close();
                }
            }
            if !self.dirty
                && row.reviewed_count > 0
                && ui
                    .button(format!("Mark folder pending ({})", row.reviewed_count))
                    .clicked()
            {
                self.queue_folder_status(&row.path, ReviewStatus::Pending);
                ui.close();
            }
            if ui.button("Copy path").clicked() {
                ui.ctx().copy_text(row.path.as_str().to_owned());
                ui.close();
            }
        });
    }

    fn show_file_name_cell(
        &mut self,
        ui: &mut Ui,
        row: &TeamyGitFolderTreeRow,
        presentation: &ReflectedValuePresentation,
        palette: &ShellThemePalette,
    ) -> Option<ShellTabOpen<TeamyGitRoute>> {
        let icon_color = if row.is_reviewed() {
            palette.muted_color()
        } else {
            palette.text_color()
        };
        ReviewIcon::File.inline(ui, 14.0, icon_color);
        let display_name = Self::format_file_label(row, presentation);
        let link_text = if row.is_reviewed() {
            RichText::new(display_name).color(palette.muted_color())
        } else {
            RichText::new(display_name)
        };
        let summary = format!(
            "{} · {} · +{} −{}",
            row.change, row.review_state, row.added_lines, row.removed_lines
        );
        let tooltip = if row.detail.is_empty() {
            format!("{}\n{summary}", row.path)
        } else {
            format!("{}\n{summary}\n{}", row.path, row.detail)
        };
        let link = ui.link(link_text).on_hover_text(tooltip);
        let mut navigation = ShellTabOpen::from_navigation_response(&link, || {
            TeamyGitRoute::review_file(self.session_id.clone(), row.path.clone())
        });
        link.context_menu(|ui| {
            if ui.button("Open in background tab").clicked() {
                navigation = Some(ShellTabOpen::Background(TeamyGitRoute::review_file(
                    self.session_id.clone(),
                    row.path.clone(),
                )));
                ui.close();
            }
            if !self.dirty {
                let (label, next) = if row.is_reviewed() {
                    ("Mark pending", ReviewStatus::Pending)
                } else {
                    ("Mark reviewed", ReviewStatus::Reviewed)
                };
                if ui.button(label).clicked() {
                    self.status_updates.push((row.path.clone(), next));
                    ui.close();
                }
            }
            if ui.button("Copy path").clicked() {
                ui.ctx().copy_text(row.path.as_str().to_owned());
                ui.close();
            }
        });
        navigation
    }

    fn show_change_cell(ui: &mut Ui, entry: &TeamyGitFolderTreeRow, palette: &ShellThemePalette) {
        if entry.is_folder {
            ui.add(
                Label::new(
                    RichText::new(&entry.change)
                        .size(12.0)
                        .color(palette.muted_color()),
                )
                .truncate()
                .selectable(false),
            );
            return;
        }
        let (marker, color) = TeamyGitChangedFileRow::marker_for_label(&entry.change, palette);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.label(
                RichText::new(marker)
                    .font(FontId::monospace(12.5))
                    .strong()
                    .color(color),
            );
            ui.add(Label::new(RichText::new(&entry.change).color(color)).truncate());
        });
    }

    fn show_review_state_cell(
        &mut self,
        ui: &mut Ui,
        entry: &TeamyGitFolderTreeRow,
        palette: &ShellThemePalette,
    ) {
        if entry.is_folder {
            let (text, color) = if entry.is_reviewed() {
                ("✓ Reviewed".to_owned(), palette.added_color())
            } else {
                (entry.review_state.clone(), palette.muted_color())
            };
            ui.add(
                Label::new(RichText::new(text).color(color))
                    .truncate()
                    .selectable(false),
            );
            return;
        }
        let (label, color, next) = if entry.is_reviewed() {
            ("✓ Reviewed", palette.added_color(), ReviewStatus::Pending)
        } else {
            ("Pending", palette.muted_color(), ReviewStatus::Reviewed)
        };
        let response = ui.add_enabled(
            !self.dirty,
            Label::new(RichText::new(label).color(color))
                .truncate()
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
            self.status_updates.push((entry.path.clone(), next));
        }
    }

    fn show_delta_cell(
        ui: &mut Ui,
        count: usize,
        prefix: &str,
        presentation: &ReflectedValuePresentation,
        active: Color32,
        muted: Color32,
        selectable: bool,
    ) {
        let (text, color) = Self::format_delta(count, prefix, presentation, active, muted);
        ui.add(
            Label::new(
                RichText::new(text)
                    .font(FontId::monospace(12.5))
                    .color(color),
            )
            .selectable(selectable),
        );
    }

    fn queue_folder_status(&mut self, folder: &RepoRelativePath, target: ReviewStatus) {
        for file in self.files {
            if file.path.at_or_below(folder) && file.status != target {
                self.status_updates.push((file.path.clone(), target));
            }
        }
    }
}

impl<'a: 'row, 'row> ReflectedTableCellRenderer<'row, ShellTabOpen<TeamyGitRoute>>
    for TeamyGitFolderTreeCellRenderer<'a>
{
    fn show_cell(
        &mut self,
        ui: &mut Ui,
        column: &ReflectedTableColumn<ShellTabOpen<TeamyGitRoute>>,
        row: ReflectedValue<'row>,
    ) -> Option<Option<ShellTabOpen<TeamyGitRoute>>> {
        let entry = row.get::<TeamyGitFolderTreeRow>()?;
        let palette = theme::palette(ui);
        let presentation = self.resolved_presentation(column).clone();

        match column.key() {
            "name" => {
                ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                if entry.is_folder {
                    self.show_folder_name_cell(ui, entry, &presentation, &palette);
                    Some(None)
                } else {
                    Some(self.show_file_name_cell(ui, entry, &presentation, &palette))
                }
            }
            "change" => {
                if presentation != ReflectedValuePresentation::Default {
                    return None;
                }
                Self::show_change_cell(ui, entry, &palette);
                Some(None)
            }
            "review_state" => {
                if presentation != ReflectedValuePresentation::Default {
                    return None;
                }
                self.show_review_state_cell(ui, entry, &palette);
                Some(None)
            }
            "added_lines" => {
                if presentation == ReflectedValuePresentation::Json {
                    return None;
                }
                Self::show_delta_cell(
                    ui,
                    entry.added_lines,
                    "+",
                    &presentation,
                    palette.added_color(),
                    palette.muted_color(),
                    !entry.is_folder,
                );
                Some(None)
            }
            "removed_lines" => {
                if presentation == ReflectedValuePresentation::Json {
                    return None;
                }
                Self::show_delta_cell(
                    ui,
                    entry.removed_lines,
                    "−",
                    &presentation,
                    palette.removed_color(),
                    palette.muted_color(),
                    !entry.is_folder,
                );
                Some(None)
            }
            _ => None,
        }
    }

    fn after_row(
        &mut self,
        ui: &mut Ui,
        row: ReflectedValue<'row>,
        row_rect: Rect,
    ) -> Option<ShellTabOpen<TeamyGitRoute>> {
        let entry = row.get::<TeamyGitFolderTreeRow>()?;
        if !entry.is_folder && self.previewed_file == Some(&entry.path) {
            let palette = theme::palette(ui);
            let indicator = Rect::from_min_size(row_rect.min, vec2(3.0, row_rect.height()));
            ui.painter()
                .rect_filled(indicator, 0.0, palette.accent_color());
        }
        None
    }
}
