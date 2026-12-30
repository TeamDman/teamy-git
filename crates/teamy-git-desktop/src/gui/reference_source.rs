use super::content_zoom;
use super::source_view::source_job;
use super::theme;
use super::wrapped_rows::WrappedRows;
use crate::domain::DiffLine;
use crate::domain::LineRange;
use crate::domain::WordWrap;
use crate::operations::FilesPreviewReport;
use cloud_terrastodon_ui_shell::shell_theme_palette::ShellThemePalette;
use eframe::egui::Align2;
use eframe::egui::FontId;
use eframe::egui::Galley;
use eframe::egui::Label;
use eframe::egui::Rect;
use eframe::egui::ScrollArea;
use eframe::egui::Sense;
use eframe::egui::Ui;
use eframe::egui::UiBuilder;
use eframe::egui::Vec2;
use eframe::egui::vec2;
use std::iter;
use std::mem;
use std::sync::Arc;

/// Scrolling is local to a pinned document. Its citations always address
/// logical file lines, even when one paragraph fills several screens.
#[derive(Debug, Default)]
pub(super) struct ReferenceSource {
    pub wrap: WordWrap,
    pub focus: Option<LineRange>,
    pub reveal: bool,
    heights: WrappedRows,
    last_size: Vec2,
    offset: Option<Vec2>,
    focus_visible: bool,
    max_width: f32,
}

fn layout(
    ui: &Ui,
    line: &DiffLine,
    width: f32,
    palette: &ShellThemePalette,
    size: f32,
) -> Arc<Galley> {
    let mut job = source_job(line, iter::empty(), palette, size);
    job.wrap.max_width = width;
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

impl ReferenceSource {
    pub fn new(focus: Option<LineRange>) -> Self {
        Self {
            focus,
            ..Self::default()
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Gutter width uses screen coordinates"
    )]
    pub fn show(&mut self, ui: &mut Ui, report: &FilesPreviewReport) {
        if report.lines.is_empty() {
            ui.label(theme::secondary("This file is empty."));
            return;
        }
        let palette = theme::palette(ui);
        content_zoom::register(ui);
        let font = FontId::monospace(content_zoom::size(ui, report.lines.len() > 4096));
        let (advance, height) = ui.fonts_mut(|fonts| {
            (
                fonts.glyph_width(&font, '0'),
                fonts.row_height(&font).ceil() + 4.,
            )
        });
        let size = ui.available_size();
        ui.shrink_clip_rect(ui.available_rect_before_wrap());
        let gutter = (report.line_count.to_string().len() as f32 + 2.) * advance;
        let wrap = self.wrap.enabled(report.path.is_markdown());
        let width = if wrap {
            (size.x - gutter - 12.).max(advance)
        } else {
            f32::INFINITY
        };
        let count = report.lines.len();
        let focus = self.focus.map(|f| f.start_line - 1).filter(|&i| i < count);
        let previous = self.offset.map(|offset| self.heights.at(offset.y));
        let reflow = self
            .heights
            .prepare_lengths(vec2(width, height), advance, count, |i| {
                report.lines[i].text.len()
            });
        if reflow {
            self.max_width = 0.;
        }
        let reveal = mem::take(&mut self.reveal)
            || self.offset.is_none()
            || (self.focus_visible && (reflow || size.y < self.last_size.y));
        let mut area = ScrollArea::new([!wrap, true])
            .id_salt(("reference-source", &report.blob_id))
            .animated(false)
            .auto_shrink([false, false]);
        if reveal {
            let row = focus.unwrap_or(0);
            self.heights.measure(row.saturating_sub(2)..row + 1, |i| {
                layout(ui, &report.lines[i], width, &palette, font.size)
                    .size()
                    .y
                    .ceil()
                    + 4.
            });
            // Leave at most two lines of context, even after a very long paragraph.
            let context = (height * 2.).min(size.y * 0.25);
            area = area.scroll_offset(vec2(0., (self.heights.top(row) - context).max(0.)));
        } else if reflow && let Some(row) = previous {
            area = area.scroll_offset(vec2(0., self.heights.top(row)));
        } else if self.last_size != size
            && let Some(offset) = self.offset
        {
            area = area.scroll_offset(offset);
        }
        self.last_size = size;
        self.focus_visible = false;
        ui.spacing_mut().item_spacing.y = 0.;
        let output = area.show_viewport(ui, |ui, viewport| {
            let first = self.heights.at(viewport.top());
            let end = (first + self.heights.span(viewport.height())).min(count);
            self.heights.measure(first..end, |i| {
                layout(ui, &report.lines[i], width, &palette, font.size)
                    .size()
                    .y
                    .ceil()
                    + 4.
            });
            ui.set_height(self.heights.total());
            ui.add_space(self.heights.top(first));
            ui.skip_ahead_auto_ids(first);
            for (i, line) in report.lines.iter().enumerate().take(end).skip(first) {
                let top = self.heights.top(i);
                if top > viewport.bottom() {
                    break;
                }
                if focus == Some(i) {
                    self.focus_visible = viewport.top() <= top + height && top < viewport.bottom();
                }
                let active = self.focus.is_some_and(|range| range.contains_line(i + 1));
                let galley = layout(ui, line, width, &palette, font.size);
                if !wrap {
                    self.max_width = self.max_width.max(gutter + galley.size().x + 12.);
                }
                let row_size = vec2(size.x, self.heights.height(i));
                let (row, _) = ui.allocate_exact_size(row_size, Sense::hover());
                paint_line(
                    ui, row, i, active, galley, gutter, advance, font.size, &palette,
                );
            }
            if !wrap {
                ui.set_min_width(self.max_width);
            }
        });
        self.offset = Some(output.state.offset);
    }
}

/// Keep line numbers fixed when scrolling the source horizontally.
#[expect(
    clippy::too_many_arguments,
    reason = "Explicit line paint parameters without an artificial parameter bag"
)]
fn paint_line(
    ui: &mut Ui,
    mut row: Rect,
    index: usize,
    active: bool,
    galley: Arc<Galley>,
    gutter: f32,
    advance: f32,
    font_size: f32,
    palette: &ShellThemePalette,
) {
    let text = Rect::from_min_size(row.left_top() + vec2(gutter, 2.), galley.size());
    let left = ui.clip_rect().left();
    let width = row.width();
    row.set_left(left);
    row.set_right(left + width);
    if active {
        ui.painter().rect_filled(row, 0., palette.selected_color());
    }
    ui.painter().text(
        row.left_top() + vec2(gutter - advance, 2.),
        Align2::RIGHT_TOP,
        (index + 1).to_string(),
        FontId::monospace(font_size),
        if active {
            palette.accent_color()
        } else {
            palette.muted_color()
        },
    );
    let mut cell = ui.new_child(UiBuilder::new().id_salt(index).max_rect(text));
    row.set_left(left + gutter);
    cell.shrink_clip_rect(row);
    cell.add(Label::new(galley).selectable(true).extend());
}
