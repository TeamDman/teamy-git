use super::ChangedFiles;
use super::PaintedRow;
use super::ReviewIcon;
use super::ReviewWindowState;
use super::compact_name;
use super::jar_filter;
use super::teamy_git_route::TeamyGitRoute;
use super::theme;
use crate::domain::ExplorerAction as Action;
use crate::domain::ExplorerLayout;
use crate::domain::ExplorerSort;
use crate::domain::FileChangeKind;
use crate::domain::SessionId;
use crate::operations::TreeEntry;
use crate::operations::TreeRow;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use cloud_terrastodon_ui_shell::shell_theme_palette::ShellThemePalette;
use eframe::egui;
use eframe::egui::Align2;
use eframe::egui::Button;
use eframe::egui::Color32;
use eframe::egui::FontId;
use eframe::egui::Painter;
use eframe::egui::Pos2;
use eframe::egui::Rect;
use eframe::egui::ScrollArea;
use eframe::egui::Stroke;
use eframe::egui::Ui;
use eframe::egui::text::LayoutJob;
use eframe::egui::text::TextWrapping;
use eframe::egui::vec2;
use std::mem;

impl ChangedFiles {
    const TREE_HEIGHT: f32 = 30.;

    pub(super) fn menu(ui: &mut Ui, state: &mut ReviewWindowState, notice: &mut Option<String>) {
        let layout = state.view.explorer_layout;
        let mut action = None;
        let label = if ui.available_width() < 150. {
            "View"
        } else {
            "View & sort"
        };
        ui.menu_button(label, |ui| {
            ui.label("Layout");
            for (value, text) in [
                (ExplorerLayout::List, "Flat list"),
                (ExplorerLayout::Tree, "Folder tree"),
            ] {
                if ui
                    .selectable_label(layout == value, text)
                    .on_hover_text(super::keybinding::hint(ui, super::UiAction::ToggleTree, "Switch layout"))
                    .clicked()
                {
                    action = Some(Action::Layout(value));
                }
            }
            ui.separator();
            let mut hover = state.view.explorer_hover_preview;
            if ui.checkbox(&mut hover, "Preview on hover").on_hover_text("Preview the file under the pointer after a short pause; folders still require a click.").changed() {
                action = Some(Action::HoverPreview(hover));
            }
            ui.separator();
            ui.label("Sort by");
            for (value, label) in [
                (ExplorerSort::Name, "Name"),
                (ExplorerSort::Status, "Change status"),
            ] {
                if ui
                    .selectable_label(state.view.explorer_sort == value, label)
                    .clicked()
                {
                    action = Some(Action::Sort(value));
                }
            }
            ui.separator();
            if ui
                .add_enabled(
                    state.view.selected_file.is_some(),
                    Button::new("Reveal current file"),
                )
                .on_hover_text(super::keybinding::hint(ui, super::UiAction::RevealFile, "Clear filters and reveal the selected file"))
                .clicked()
            {
                action = Some(Action::Reveal);
            }
            if ui.button("Expand all folders").clicked() {
                action = Some(Action::ExpandAll);
            }
            if ui.button("Collapse all folders").clicked() {
                action = Some(Action::CollapseAll);
            }
            if action.is_some() {
                ui.close();
            }
        })
        .response
        .on_hover_text(super::keybinding::hint(ui, super::UiAction::ToggleTree, "File layout and folder controls"));
        if let Some(action) = action
            && let Err(error) = state.configure_explorer(action, state.view.view_revision)
        {
            *notice = Some(error.to_string());
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Raw scroll offsets and tree depth are measured in points"
    )]
    pub(super) fn tree(
        &mut self,
        ui: &mut Ui,
        state: &mut ReviewWindowState,
        notice: &mut Option<String>,
        open_first: bool,
    ) -> Option<ShellTabOpen<TeamyGitRoute>> {
        let pos = self.cursor_offset(ui, state, Self::TREE_HEIGHT, state.tree_rows.len());
        let target = state.take_explorer_target();
        let session_id = state.session.session_id.clone();
        let rows = &state.tree_rows;
        let selected = state.view.selected_file.as_ref();
        let mut chosen = None;
        let mut shell_open = None;
        let mut hovered = None;
        let mut scroll = ScrollArea::vertical()
            .id_salt("changed-tree")
            .auto_shrink([false, false])
            .animated(false);
        let height = ui.available_height();
        let chosen_index = || {
            rows.iter()
                .position(|row| !row.is_folder() && Some(&row.path) == selected)
        };
        let reveal = mem::take(&mut state.reveal_tree)
            || !self.previous_filter.is_empty()
            || (state.view.explorer_anchor.is_none()
                && height < self.viewport_height
                && chosen_index()
                    .is_some_and(|index| self.clipped(ui, index, height, Self::TREE_HEIGHT)));
        if let Some(offset) = pos {
            scroll = scroll.vertical_scroll_offset(offset);
        } else if let Some(index) = target {
            scroll = scroll.vertical_scroll_offset(Self::anchored_offset(
                ui,
                Self::TREE_HEIGHT,
                index,
                rows.len(),
            ));
        } else if reveal {
            let index = chosen_index().unwrap_or(0);
            let stride = Self::TREE_HEIGHT + ui.spacing().item_spacing.y;
            scroll = scroll
                .vertical_scroll_offset(((index as f32 + 0.5) * stride - height * 0.5).max(0.));
        }
        self.viewport_height = height;
        self.previous_filter.clone_from(&state.file_filter);
        self.revealed = None;
        let shown = scroll.show_rows(ui, Self::TREE_HEIGHT, rows.len(), |ui, visible| {
            for i in visible {
                let row = &rows[i];
                let current = Some(&row.path) == selected && !row.is_folder();
                let (clicked, open, hover) = self.tree_row(ui, &session_id, i, row, current);
                if clicked {
                    chosen = Some(i);
                }
                if open.is_some() {
                    shell_open = open;
                }
                if hover && !row.is_folder() {
                    hovered = Some(row.path.clone());
                }
            }
        });
        self.scroll_y = shown.state.offset.y;
        state.explorer_first = self.first;
        let hover_enabled = state.view.explorer_hover_preview
            && chosen.is_none()
            && shell_open.is_none()
            && !open_first;
        if let Some(path) = self.hover_target(ui, hovered, hover_enabled) {
            self.preview_hovered(state, path, notice);
            return None;
        }
        if shell_open.is_some() {
            return shell_open;
        }
        let result = if let Some(i) = chosen {
            let row = &rows[i];
            let path = row.path.clone();
            match row.entry {
                TreeEntry::Folder { expanded } => {
                    let action = if expanded {
                        Action::Collapse(path)
                    } else {
                        Action::Expand(path)
                    };
                    state.configure_explorer(action, state.view.view_revision)
                }
                TreeEntry::File { .. } if selected != Some(&path) => state.preview_file(path),
                TreeEntry::File { .. } => Ok(()),
            }
        } else if open_first
            && let Some(&index) = state.matching_files.first()
            && let Some(file) = state.files.get(index)
        {
            state.preview_file(file.path.clone())
        } else {
            Ok(())
        };
        if let Err(error) = result {
            *notice = Some(error.to_string());
        }
        None
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Indentation is capped to keep file names visible"
    )]
    fn tree_row(
        &mut self,
        ui: &mut Ui,
        session_id: &SessionId,
        index: usize,
        row: &TreeRow,
        selected: bool,
    ) -> (bool, Option<ShellTabOpen<TeamyGitRoute>>, bool) {
        let focused = self.focused_index == Some(index);
        let (rect, response) =
            Self::row_button(ui, &row.path, selected, focused, Self::TREE_HEIGHT, 5.);
        self.track_first(ui, index, rect);
        let palette = theme::palette(ui);
        let painter = ui.painter();
        let indent = (row.depth as f32 * 11.).min(rect.width() * 0.23);
        let mut start = rect.left_center() + vec2(6. + indent, 0.);
        let mut end = rect.right() - 6.;
        let reviewed = row.reviewed_count == row.file_count;
        let mut text_color = if selected {
            palette.accent_color()
        } else if reviewed {
            palette.muted_color()
        } else {
            palette.text_color()
        };
        let mut badge = None;
        match row.entry {
            TreeEntry::Folder { expanded } => {
                let count;
                (start, end, count) =
                    Self::draw_folder(painter, row, rect, start, expanded, &palette);
                badge = Some(count);
                text_color = palette.text_color();
            }
            TreeEntry::File { change_kind } => {
                let (label, color) = Self::marker(change_kind, &palette);
                painter.text(
                    start + vec2(4., 0.),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::monospace(13.),
                    color,
                );
                start.x += 17.;
                if reviewed {
                    ReviewIcon::Check.paint(
                        painter,
                        Rect::from_center_size(rect.right_center() - vec2(10., 0.), vec2(15., 15.)),
                        palette.added_color(),
                    );
                    end -= 16.;
                }
                if let Some(jar) = &row.jar {
                    let text = jar_filter::short(jar);
                    badge = self.probe.as_ref().map(|_| text.to_owned());
                    let stats = painter.text(
                        egui::pos2(end, rect.center().y),
                        Align2::RIGHT_CENTER,
                        text,
                        FontId::proportional(12.),
                        jar_filter::tint(jar.kind, &palette),
                    );
                    end = stats.left() - 5.;
                }
            }
        }
        let font = if row.is_folder() {
            FontId::new(14., theme::heading_family())
        } else {
            FontId::proportional(14.)
        };
        let width = end - start.x;
        let title = if row.is_folder() {
            compact_name::path(ui, &row.label, &font, width - 2.).into_owned()
        } else {
            self.names.file(ui, &row.path, &font, width - 2.)
        };
        let mut job = LayoutJob::simple_singleline(title, font, text_color);
        job.wrap = TextWrapping::truncate_at_width((end - start.x).max(1.));
        let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
        if let Some(probe) = &mut self.probe {
            probe.record(
                ui,
                index,
                PaintedRow {
                    path: &row.path,
                    folder: row.is_folder(),
                    rect,
                    label: galley
                        .rows
                        .first()
                        .map_or_else(String::new, |line| line.text()),
                    parent: None,
                    badge,
                },
            );
        }
        painter.galley(start - vec2(0., galley.size().y / 2.), galley, text_color);
        let response = response.on_hover_text(Self::tree_tip(row));
        let hovered = response.hovered();
        if row.is_folder() {
            return (response.clicked(), None, hovered);
        }
        let (clicked, open) = Self::file_row_navigation(&response, session_id, &row.path);
        (clicked, open, hovered)
    }

    fn tree_tip(row: &TreeRow) -> String {
        if let Some(jar) = &row.jar {
            return format!(
                "{}\n{}\n{}",
                row.path,
                jar.kind.label(),
                jar_filter::detail(jar)
            );
        }
        format!(
            "{}\n{} of {} reviewed    +{}  −{}",
            row.path,
            row.reviewed_count,
            row.file_count,
            row.added_line_count,
            row.deleted_line_count
        )
    }

    fn draw_folder(
        painter: &Painter,
        row: &TreeRow,
        rect: Rect,
        mut start: Pos2,
        expanded: bool,
        palette: &ShellThemePalette,
    ) -> (Pos2, f32, String) {
        let reviewed = row.reviewed_count == row.file_count;
        let color = if reviewed {
            palette.added_color()
        } else {
            palette.accent_color()
        };
        let points = if expanded {
            [vec2(0., -2.), vec2(4., 2.), vec2(8., -2.)]
        } else {
            [vec2(2., -4.), vec2(6., 0.), vec2(2., 4.)]
        };
        for edge in points.windows(2) {
            painter.line_segment([start + edge[0], start + edge[1]], Stroke::new(1.5, color));
        }
        start.x += 12.;
        ReviewIcon::Folder.paint(
            painter,
            Rect::from_center_size(start + vec2(8., 0.), vec2(16., 16.)),
            color,
        );
        start.x += 22.;
        let count = if row.reviewed_count == 0 {
            row.file_count.to_string()
        } else {
            format!("{}/{}", row.reviewed_count, row.file_count)
        };
        let stats = painter.text(
            rect.right_center() - vec2(5., 0.),
            Align2::RIGHT_CENTER,
            &count,
            FontId::monospace(12.),
            color,
        );
        let end = stats.left() - 6.;

        (start, end, count)
    }
}

impl ChangedFiles {
    pub(super) const fn marker(
        kind: FileChangeKind,
        palette: &ShellThemePalette,
    ) -> (&'static str, Color32) {
        match kind {
            FileChangeKind::Added => ("A", palette.added_color()),
            FileChangeKind::Modified => ("M", palette.warning_color()),
            FileChangeKind::Deleted => ("D", palette.error_color()),
            FileChangeKind::Renamed => ("R", palette.accent_color()),
        }
    }
}
