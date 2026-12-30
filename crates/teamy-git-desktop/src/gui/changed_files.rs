use super::ExplorerNames;
use super::ExplorerProbe;
use super::PaintedRow;
use super::ReviewIcon;
use super::ReviewWindowState;
use super::compact_name;
use super::jar_filter;
use super::teamy_git_route::TeamyGitRoute;
use super::theme;
use crate::domain::ExplorerFocus;
use crate::domain::ExplorerRowAction;
use crate::domain::FileChangeKind;
use crate::domain::FileFilter;
use crate::domain::GitFileMode;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::SessionId;
use crate::operations::ChangedFileReport;
use cloud_terrastodon_ui_shell::shell_icon::ShellIcon;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use eframe::egui::Align;
use eframe::egui::Align2;
use eframe::egui::Button;
use eframe::egui::Color32;
use eframe::egui::ComboBox;
use eframe::egui::FontId;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::Pos2;
use eframe::egui::ProgressBar;
use eframe::egui::Rect;
use eframe::egui::Response;
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::Sense;
use eframe::egui::Stroke;
use eframe::egui::StrokeKind;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::WidgetInfo;
use eframe::egui::WidgetType;
use eframe::egui::text::LayoutJob;
use eframe::egui::text::TextWrapping;
use eframe::egui::vec2;
use std::time::Duration;

#[derive(Debug, Default)]
pub(super) struct ChangedFiles {
    pub focus: bool,
    pub(super) names: ExplorerNames,
    pub(super) first: Option<usize>,
    pub(super) focused_index: Option<usize>,
    pub(super) reveal_cursor: bool,
    pub(super) probe: Option<ExplorerProbe>,
    pub(super) revealed: Option<RepoRelativePath>,
    pub(super) previous_filter: FileFilter,
    pub(super) viewport_height: f32,
    pub(super) scroll_y: f32,
    pub(super) hovered_file: Option<(RepoRelativePath, f64)>,
}

impl ChangedFiles {
    const KINDS: [(Option<FileChangeKind>, &'static str); 5] = [
        (None, "All changes"),
        (Some(FileChangeKind::Added), "Added"),
        (Some(FileChangeKind::Modified), "Modified"),
        (Some(FileChangeKind::Renamed), "Renamed"),
        (Some(FileChangeKind::Deleted), "Deleted"),
    ];

    fn label<T: PartialEq + Copy>(
        choices: &[(Option<T>, &'static str)],
        selection: Option<T>,
    ) -> &'static str {
        choices
            .iter()
            .find(|(item, _)| *item == selection)
            .map_or(choices[0].1, |(_, label)| *label)
    }

    pub(super) fn kind_filter(ui: &mut Ui, selection: &mut Option<FileChangeKind>) {
        let current = Self::label(&Self::KINDS, *selection);
        ComboBox::from_id_salt("change-kind")
            .selected_text(current)
            .width(110.)
            .show_ui(ui, |ui| {
                for (kind, label) in Self::KINDS {
                    ui.selectable_value(selection, kind, label);
                }
            });
    }
}

impl ChangedFiles {
    const HEIGHT: f32 = 49.;

    const STATUSES: [(Option<ReviewStatus>, &'static str); 3] = [
        (None, "All files"),
        (Some(ReviewStatus::Pending), "Pending"),
        (Some(ReviewStatus::Reviewed), "Reviewed"),
    ];

    pub fn show(
        &mut self,
        ui: &mut Ui,
        state: &mut ReviewWindowState,
        notice: &mut Option<String>,
    ) -> (bool, Option<ShellTabOpen<TeamyGitRoute>>) {
        let compact = ui.available_height() < 320.;
        let search = ui
            .horizontal(|ui| {
                if ui.available_width() < 160. {
                    ui.spacing_mut().item_spacing.x = 4.;
                    ui.spacing_mut().button_padding.x = 4.;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let clicked = ReviewIcon::Search
                        .button(
                            ui,
                            &super::keybinding::hint(
                                ui,
                                super::UiAction::SearchFiles,
                                "Search across filtered files",
                            ),
                        )
                        .clicked();
                    Self::menu(ui, state, notice);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        if compact {
                            let name = if state.file_filter.is_empty() {
                                "Filters"
                            } else {
                                "Filters •"
                            };
                            ui.menu_button(name, |ui| {
                                ui.set_width(220.);
                                Self::progress(ui, state);
                                let mut filter = state.file_filter.clone();
                                Self::options(ui, state, &mut filter);
                                if filter != state.file_filter {
                                    state.file_filter = filter;
                                    state.rebuild_matches();
                                }
                                Self::totals(ui, state);
                            });
                            return;
                        }
                        let heading = if ui.available_width() < 112. {
                            "Files"
                        } else {
                            "Changed files"
                        };
                        let size = if ui.available_width() < 48. { 16. } else { 18. };
                        ui.add(Label::new(theme::title(heading, size)).truncate());
                    });
                    clicked
                })
                .inner
            })
            .inner;
        if !compact {
            Self::progress(ui, state);
            ui.add_space(3.);
        }
        let open_first = self.filter(ui, state, notice, compact);
        ui.separator();
        if state.matching_files.is_empty() {
            if Self::explain_hidden(ui, state) {
                return (search, None);
            }
            ui.label(theme::secondary(if state.files.is_empty() {
                "This comparison has no changes."
            } else if state.file_filter.status == Some(ReviewStatus::Pending)
                && state.session.reviewed_files.len() == state.files.len()
            {
                "All files reviewed."
            } else {
                "No files match this filter."
            }));
            return (search, None);
        }
        ui.spacing_mut().item_spacing.y = 2.;
        self.first = None;
        self.names.prepare(&state.session.comparison, &state.files);
        self.keyboard(ui, state, notice);
        let shell_open = if state.show_tree() {
            self.tree(ui, state, notice, open_first)
        } else {
            self.list(ui, state, notice, open_first)
        };
        (search, shell_open)
    }

    fn list(
        &mut self,
        ui: &mut Ui,
        state: &mut ReviewWindowState,
        notice: &mut Option<String>,
        open_first: bool,
    ) -> Option<ShellTabOpen<TeamyGitRoute>> {
        let mut scroll = ScrollArea::vertical()
            .id_salt("changed-files")
            .animated(false)
            .auto_shrink([false, false]);
        let height = ui.available_height();
        let clipped = state.view.explorer_anchor.is_none()
            && height < self.viewport_height
            && state
                .file_position()
                .is_some_and(|i| self.clipped(ui, i, height, Self::HEIGHT));
        self.viewport_height = height;
        if clipped
            || self.previous_filter != state.file_filter
            || self.revealed != state.view.selected_file
        {
            self.previous_filter.clone_from(&state.file_filter);
            self.revealed.clone_from(&state.view.selected_file);
            let offset = Self::offset(ui, state.file_position().unwrap_or(0));
            scroll = scroll.vertical_scroll_offset(offset);
        }
        if let Some(index) = state.take_explorer_target() {
            let offset = Self::anchored_offset(ui, Self::HEIGHT, index, state.matching_files.len());
            scroll = scroll.vertical_scroll_offset(offset);
        }
        if let Some(offset) =
            self.cursor_offset(ui, state, Self::HEIGHT, state.matching_files.len())
        {
            scroll = scroll.vertical_scroll_offset(offset);
        }
        let session_id = state.session.session_id.clone();
        let mut chosen = open_first.then_some(0);
        let mut shell_open = None;
        let mut hovered = None;
        let shown = scroll.show_rows(ui, Self::HEIGHT, state.matching_files.len(), |ui, rows| {
            for i in rows {
                let file = &state.files[state.matching_files[i]];
                let selected = Some(&file.path) == state.view.selected_file.as_ref();
                let (clicked, open, hover) = self.row(ui, &session_id, i, file, selected);
                if clicked {
                    chosen = Some(i);
                }
                if open.is_some() {
                    shell_open = open;
                }
                if hover {
                    hovered = Some(file.path.clone());
                }
            }
        });
        self.scroll_y = shown.state.offset.y;
        state.explorer_first = self.first;
        let hover = self.hover_target(
            ui,
            hovered,
            state.view.explorer_hover_preview && chosen.is_none() && shell_open.is_none(),
        );
        if let Some(path) = hover {
            self.preview_hovered(state, path, notice);
        } else if shell_open.is_none()
            && let Some(i) = chosen
        {
            let path = &state.files[state.matching_files[i]].path;
            if Some(path) != state.view.selected_file.as_ref()
                && let Err(error) = state.preview_file(path.clone())
            {
                *notice = Some(error.to_string());
            }
        }
        shell_open
    }

    /// Align the preferred row to the top, with a full last page if possible.
    #[expect(
        clippy::cast_precision_loss,
        reason = "Offsets are measured in egui points"
    )]
    pub(super) fn anchored_offset(ui: &Ui, height: f32, index: usize, count: usize) -> f32 {
        let gap = ui.spacing().item_spacing.y;
        let pitch = height + gap;
        let end = (count as f32 * pitch - gap - ui.available_height()).max(0.);
        (index as f32 * pitch).min(end)
    }

    pub(super) fn track_first(&mut self, ui: &Ui, index: usize, rect: Rect) {
        if self.first.is_none() && ExplorerProbe::visible_bounds(ui, rect).is_some() {
            self.first = Some(index);
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Only visible scroll coordinates are measured in points"
    )]
    pub(super) fn clipped(&self, ui: &Ui, index: usize, height: f32, row: f32) -> bool {
        let top = index as f32 * (row + ui.spacing().item_spacing.y) - self.scroll_y;
        let center = top + row * 0.5;
        (0. ..self.viewport_height).contains(&center) && top + row > height
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Offsets only position visible rows within the scroll area"
    )]
    fn offset(ui: &Ui, index: usize) -> f32 {
        let stride = Self::HEIGHT + ui.spacing().item_spacing.y;
        ((index as f32 + 0.5) * stride - ui.available_height() / 2.).max(0.)
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Progress is only drawn at pixel precision"
    )]
    fn progress(ui: &mut Ui, state: &ReviewWindowState) {
        let marked = state.session.reviewed_files.len();
        let total = state.files.len();
        if marked > 0 && total > 0 {
            let palette = theme::palette(ui);
            ui.label(theme::secondary(format!("{marked} of {total} reviewed")).size(13.));
            ui.scope(|ui| {
                ui.visuals_mut().extreme_bg_color = palette.line_color();
                ui.add(
                    ProgressBar::new(marked as f32 / total as f32)
                        .desired_height(4.)
                        .fill(palette.accent_color()),
                );
            });
        }
    }

    fn filter(
        &mut self,
        ui: &mut Ui,
        state: &mut ReviewWindowState,
        notice: &mut Option<String>,
        compact: bool,
    ) -> bool {
        let input_id = ui.make_persistent_id("changed-file-filter");
        let step_in = ui.is_enabled()
            && ui.memory(|m| m.has_focus(input_id))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown));
        let mut filter = state.file_filter.clone();
        let hint = if ui.available_width() < 156. {
            "Find a file".to_owned()
        } else {
            super::keybinding::hint(ui, super::UiAction::FindFile, "Find a file")
        };
        let response = ui.add(
            TextEdit::singleline(&mut filter.query)
                .id(input_id)
                .desired_width(f32::INFINITY)
                .margin(8)
                .hint_text(hint),
        );
        if self.focus {
            response.request_focus();
            self.focus = false;
        }
        let open_first =
            ui.is_enabled() && response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if ui.is_enabled() && response.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
            filter = FileFilter::default();
        }
        if !compact {
            Self::options(ui, state, &mut filter);
        }
        if filter != state.file_filter {
            state.file_filter = filter;
            state.rebuild_matches();
        }
        if !compact {
            Self::totals(ui, state);
        }
        if step_in
            && !state.matching_files.is_empty()
            && let Err(error) = state.focus_explorer(
                ExplorerFocus::Action(ExplorerRowAction::First),
                state.view.view_revision,
            )
        {
            *notice = Some(error.to_string());
        }
        if !state.file_filter.is_empty()
            && state.view.selected_file.is_some()
            && state.file_position().is_none()
        {
            ui.add(Label::new(theme::secondary("Open file outside filter").size(12.)).truncate())
                .on_hover_text("The reader keeps your place while you filter. Use Next or Previous to open a match.");
        }
        open_first
    }

    fn options(ui: &mut Ui, state: &ReviewWindowState, filter: &mut FileFilter) {
        Self::filter_choices(ui, filter);
        if let Some(counts) = &state.jar_counts {
            Self::jar_choices(ui, &mut filter.jar_kind, counts);
        }
        Self::content_choices(ui, &mut filter.content, state.content_counts);
    }

    fn filter_choices(ui: &mut Ui, filter: &mut FileFilter) {
        let status = Self::label(&Self::STATUSES, filter.status);
        let progress = |ui: &mut Ui, selection: &mut Option<ReviewStatus>| {
            for (value, label) in Self::STATUSES {
                ui.selectable_value(selection, value, label);
            }
        };
        if ui.available_width() < 220. {
            let kind = Self::label(&Self::KINDS, filter.kind);
            let label = match (filter.kind, filter.status) {
                (Some(_), Some(_)) => format!("{kind} · {status}"),
                (_, Some(_)) => status.to_owned(),
                _ => kind.to_owned(),
            };
            ComboBox::from_id_salt("file-filters")
                .selected_text(&label)
                .width(ui.available_width())
                .truncate()
                .show_ui(ui, |ui| {
                    for (value, name) in Self::KINDS {
                        ui.selectable_value(&mut filter.kind, value, name);
                    }
                    ui.separator();
                    progress(ui, &mut filter.status);
                })
                .response
                .on_hover_text(format!("{kind} · {status}"));
        } else {
            ui.horizontal(|ui| {
                Self::kind_filter(ui, &mut filter.kind);
                ComboBox::from_id_salt("review-progress")
                    .selected_text(status)
                    .width(94.)
                    .show_ui(ui, |ui| progress(ui, &mut filter.status));
            });
        }
    }

    fn totals(ui: &mut Ui, state: &mut ReviewWindowState) {
        if let Some(counts) = &state.jar_counts {
            let unknown = counts.unclassified;
            let lines = counts.line_numbers_only;
            let n = state.matching_files.len();
            ui.horizontal_wrapped(|ui| {
                let label = if state.file_filter.is_empty() {
                    if unknown > 0 {
                        format!("{n} changed   ·   {unknown} unclassified")
                    } else if lines > 0 {
                        format!("{n} changed   ·   {lines} line-only")
                    } else {
                        format!("{n} changed")
                    }
                } else {
                    format!("{n} of {} changed", state.files.len())
                };
                ui.label(theme::secondary(label).size(13.));
                if !state.file_filter.is_empty()
                    && ui
                        .add(Button::new("Clear").frame_when_inactive(false))
                        .clicked()
                {
                    state.file_filter = FileFilter::default();
                    state.rebuild_matches();
                }
            });
            return;
        }
        let mut plus = 0;
        let mut minus = 0;
        for &i in &state.matching_files {
            plus += state.files[i].added_line_count;
            minus += state.files[i].deleted_line_count;
        }
        ui.horizontal_wrapped(|ui| {
            let n = state.matching_files.len();
            let summary = if state.file_filter.is_empty() {
                if n == 1 {
                    "1 file".to_owned()
                } else {
                    format!("{n} files")
                }
            } else {
                format!("{n} of {}", state.files.len())
            };
            ui.label(theme::secondary(summary).size(13.));
            if n > 0 && !state.view.diff.eol.is_exact() {
                ui.spacing_mut().item_spacing.x = 5.;
                ui.label(theme::secondary("Raw").size(12.)).on_hover_text(
                    "File list totals include CRLF changes. The reader aligns those lines.",
                );
            }
            if n > 0 {
                let palette = theme::palette(ui);
                ui.label(
                    RichText::new(format!("+{plus}"))
                        .color(palette.added_color())
                        .size(13.),
                );
                ui.label(
                    RichText::new(format!("−{minus}"))
                        .color(palette.error_color())
                        .size(13.),
                );
            }
            if !state.file_filter.is_empty()
                && ui
                    .add(Button::new("Clear").frame_when_inactive(false))
                    .clicked()
            {
                state.file_filter = FileFilter::default();
                state.rebuild_matches();
            }
        });
    }

    fn stats(file: &ChangedFileReport) -> String {
        if let Some(jar) = &file.jar {
            return jar_filter::label(jar).to_owned();
        }
        if file.rust_formatting {
            return "Rust format".to_owned();
        }
        if file.java_spacing.is_some() {
            return "Spacing".to_owned();
        }
        if let Some(detail) = file.text_equivalence {
            return match (
                detail.banner_side,
                detail.line_endings || detail.final_newline,
            ) {
                (Some(_), true) => "Banner + EOL",
                (Some(_), false) => "Banner",
                (None, _) => "EOL only",
            }
            .to_owned();
        }
        if file.added_line_count == 0 && file.deleted_line_count == 0 {
            match file.head_mode.or(file.base_mode) {
                Some(GitFileMode::Submodule) => return "Submodule".into(),
                Some(GitFileMode::Symlink) => return "Symlink".into(),
                Some(GitFileMode::Executable) if file.base_mode != file.head_mode => {
                    return "Executable".into();
                }
                Some(GitFileMode::Regular) if file.base_mode == Some(GitFileMode::Executable) => {
                    return "Regular".into();
                }
                _ => {}
            }
            if file.old_path.is_some() {
                return "Renamed".into();
            }
        }
        format!("+{}  −{}", file.added_line_count, file.deleted_line_count)
    }

    pub(super) fn row_button(
        ui: &mut Ui,
        path: &RepoRelativePath,
        selected: bool,
        focused: bool,
        height: f32,
        radius: f32,
    ) -> (Rect, Response) {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::CLICK);
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::Button, ui.is_enabled(), selected, path.as_str())
        });
        let palette = theme::palette(ui);
        let painter = ui.painter();
        if selected || response.hovered() || focused {
            painter.rect_filled(
                rect,
                radius,
                if selected {
                    palette.selected_color()
                } else {
                    palette.hover_color()
                },
            );
        }
        if focused {
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(1.5, palette.accent_color()),
                StrokeKind::Inside,
            );
        }
        (rect, response)
    }

    pub(super) fn hover_target(
        &mut self,
        ui: &Ui,
        path: Option<RepoRelativePath>,
        enabled: bool,
    ) -> Option<RepoRelativePath> {
        let Some(path) = path.filter(|_| enabled && !ui.input(|i| i.pointer.any_down())) else {
            self.hovered_file = None;
            return None;
        };
        let now = ui.input(|i| i.time);
        let start = match &self.hovered_file {
            Some((old, start)) if old == &path => *start,
            _ => {
                self.hovered_file = Some((path.clone(), now));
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

    pub(super) fn preview_hovered(
        &mut self,
        state: &mut ReviewWindowState,
        path: RepoRelativePath,
        notice: &mut Option<String>,
    ) {
        if state.view.selected_file.as_ref() != Some(&path) {
            if let Err(error) = state.preview_file(path.clone()) {
                *notice = Some(error.to_string());
            } else {
                // A hover preview must not pull the scroll area away from the pointer.
                self.revealed = Some(path);
                state.reveal_tree = false;
                state.explorer_target = None;
            }
        }
    }

    fn draw_row_text(
        &self,
        ui: &Ui,
        pos: Pos2,
        text: String,
        width: f32,
        font: FontId,
        tint: Color32,
    ) -> Option<String> {
        if width < 36. {
            return None;
        }
        let mut row = LayoutJob::simple_singleline(text, font, tint);
        row.wrap = TextWrapping::truncate_at_width(width.max(1.));
        let galley = ui.fonts_mut(|fonts| fonts.layout_job(row));
        let label = self
            .probe
            .as_ref()
            .and_then(|_| galley.rows.first().map(|row| row.text()));
        ui.painter().galley(pos, galley, tint);
        label
    }

    pub(super) fn file_row_navigation(
        response: &Response,
        session_id: &SessionId,
        path: &RepoRelativePath,
    ) -> (bool, Option<ShellTabOpen<TeamyGitRoute>>) {
        match ShellTabOpen::from_navigation_item(
            response,
            || TeamyGitRoute::review_file(session_id.clone(), path.clone()),
            |drag| {
                path.file_name().clone_into(&mut drag.title);
                drag.icon = ShellIcon::from_vector(|painter, rect, color| {
                    ReviewIcon::File.paint(painter, rect, color);
                });
            },
        ) {
            Some(ShellTabOpen::Current(_)) => (true, None),
            other => (false, other),
        }
    }

    fn row(
        &mut self,
        ui: &mut Ui,
        session_id: &SessionId,
        index: usize,
        file: &ChangedFileReport,
        selected: bool,
    ) -> (bool, Option<ShellTabOpen<TeamyGitRoute>>, bool) {
        let focused = self.focused_index == Some(index);
        let (rect, response) =
            Self::row_button(ui, &file.path, selected, focused, Self::HEIGHT, 6.);
        self.track_first(ui, index, rect);
        let palette = theme::palette(ui);
        let painter = ui.painter();
        let (label, color) = Self::marker(file.change_kind, &palette);
        let top = rect.left_top();
        painter.text(
            top + vec2(9., 5.),
            Align2::LEFT_TOP,
            label,
            FontId::monospace(14.),
            color,
        );
        if file.status == ReviewStatus::Reviewed {
            ReviewIcon::Check.paint(
                painter,
                Rect::from_min_size(top + vec2(5., 25.), vec2(16., 16.)),
                palette.accent_color(),
            );
        }
        let width = rect.width() - 34.;
        let font = FontId::new(14., theme::heading_family());
        let title = self.names.file(ui, &file.path, &font, width - 3.);
        let label = self.draw_row_text(
            ui,
            top + vec2(26., 3.),
            title,
            width,
            font,
            if selected {
                palette.accent_color()
            } else if file.status == ReviewStatus::Reviewed {
                palette.muted_color()
            } else {
                palette.text_color()
            },
        );
        let stats = if let Some(jar) = &file.jar
            && width < 100.
        {
            jar_filter::short(jar).to_owned()
        } else {
            Self::stats(file)
        };
        let stat_color = file.jar.as_ref().map_or_else(
            || palette.muted_color(),
            |change| jar_filter::tint(change.kind, &palette),
        );
        let stat_font = if file.jar.is_some() {
            FontId::proportional(12.5)
        } else {
            FontId::monospace(12.)
        };
        let stat_rect = painter.text(
            rect.right_bottom() - vec2(8., 5.),
            Align2::RIGHT_BOTTOM,
            &stats,
            stat_font,
            stat_color,
        );
        let parent = file
            .path
            .as_str()
            .rsplit_once('/')
            .map_or("Root", |(dir, _)| dir);
        let room = width - stat_rect.width() - 8.;
        let font = FontId::proportional(12.5);
        let parent = compact_name::path(ui, parent, &font, room - 3.).into_owned();
        let parent = self.draw_row_text(
            ui,
            top + vec2(26., 24.),
            parent,
            room,
            font,
            palette.muted_color(),
        );
        if let Some(probe) = &mut self.probe {
            probe.record(
                ui,
                index,
                PaintedRow {
                    path: &file.path,
                    folder: false,
                    rect,
                    label: label.unwrap_or_default(),
                    parent,
                    badge: Some(stats),
                },
            );
        }
        let response = response.on_hover_text(Self::file_tip(file));
        let hovered = response.hovered();
        let (clicked, open) = Self::file_row_navigation(&response, session_id, &file.path);
        (clicked, open, hovered)
    }

    fn file_tip(file: &ChangedFileReport) -> String {
        let path = file.old_path.as_ref().map_or_else(
            || file.path.to_string(),
            |old| format!("{old}\n→ {}", file.path),
        );
        if let Some(jar) = &file.jar {
            return format!("{path}\n{}\n{}", jar.kind.label(), jar_filter::detail(jar));
        }
        let evidence = file
            .text_equivalence
            .map(Self::equivalence_hint)
            .or_else(|| file.java_spacing.map(Self::spacing_hint))
            .or_else(|| {
                file.rust_formatting
                    .then(|| "Recognized Rust formatting; not semantic proof".to_owned())
            });
        if let Some(detail) = evidence {
            format!(
                "{path}\n{}\n+{}  −{}",
                detail, file.added_line_count, file.deleted_line_count
            )
        } else if file.anchorable {
            path
        } else if file.base_anchorable {
            format!("{path}\nBase comments available")
        } else {
            format!("{path}\nRead only · comments unavailable")
        }
    }
}
