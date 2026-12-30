use super::ReviewBody;
use super::SourceNavigator;
use super::display_row::DisplayRow;
use super::source_grid::SourceGrid;
use super::source_rows::SourceRows;
use super::source_view::show_ending;
use super::source_view::source_job;
use super::theme;
use crate::document::SourceDiff;
use crate::domain::DiffLine;
use cloud_terrastodon_ui_shell::shell_theme_palette::ShellThemePalette;
use eframe::egui::Galley;
use eframe::egui::ScrollArea;
use eframe::egui::Sense;
use eframe::egui::Ui;
use eframe::egui::text::CCursor;
use eframe::egui::vec2;
use std::iter;
use std::mem;
use std::sync::Arc;

fn layout(ui: &Ui, grid: SourceGrid, line: &DiffLine, palette: &ShellThemePalette) -> Arc<Galley> {
    let mut job = source_job(line, iter::empty(), palette, grid.font_size);
    job.wrap.max_width = grid.wrap_width();
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

fn measure(
    ui: &Ui,
    grid: SourceGrid,
    diff: &SourceDiff,
    row: DisplayRow,
    palette: &ShellThemePalette,
) -> f32 {
    let height = |index: usize| {
        let line = &diff.lines[index];
        let text = layout(ui, grid, line, palette).size().y.ceil() + 4.;
        let ending = if show_ending(line) { 17. } else { 0. };
        text.max(grid.height) + ending
    };
    match row {
        DisplayRow::Gap { .. } => grid.height,
        DisplayRow::Unified(index) => height(index),
        DisplayRow::Split(pair) => pair
            .base_index
            .map_or(0., height)
            .max(pair.head_index.map_or(0., height)),
    }
}

impl ReviewBody<'_> {
    pub(super) fn wrapped_source(
        &mut self,
        ui: &mut Ui,
        grid: SourceGrid,
        diff: &SourceDiff,
        navigator: &mut SourceNavigator,
        rows: &mut SourceRows,
    ) {
        let palette = theme::palette(ui);
        let mut heights = mem::take(&mut rows.wrapped);
        let previous = navigator.offset.map(|offset| heights.at(offset.y));
        let size = vec2(grid.wrap_width(), grid.height);
        let reflow = heights.prepare(size, grid.advance, rows, diff);
        let available = vec2(size.x, ui.available_height());
        let mut area = ScrollArea::vertical()
            .id_salt("wrapped-rows")
            .auto_shrink([false, false])
            .animated(false);
        let jump = navigator.prepare_wrap(available, reflow);
        let target_row = if jump {
            navigator
                .row
                .or_else(|| navigator.initial_scroll_row.take())
        } else {
            None
        };
        if let Some(index) = target_row {
            // Measure a screenful above the target before calculating its
            // exact offset. This also handles paragraphs taller than the pane.
            let row = rows.position(index);
            let span = heights.span(available.y);
            heights.measure(row.saturating_sub(span)..row + 1, |i| {
                measure(ui, grid, diff, rows.row(i), &palette)
            });
            let character = navigator.column.unwrap_or(1) - 1;
            let galley = layout(ui, grid, &diff.lines[index], &palette);
            let cursor = galley.pos_from_cursor(CCursor::new(character));
            let y = heights.top(row) + 2. + cursor.center().y;
            area = area.vertical_scroll_offset((y - available.y * 0.5).max(0.));
        } else if grid.jumping
            && let Some((row, clipped)) = navigator.wrapped_top
            && row < rows.len()
        {
            heights.measure(row..row + 1, |i| {
                measure(ui, grid, diff, rows.row(i), &palette)
            });
            area = area.vertical_scroll_offset(heights.top(row) + clipped.min(heights.height(row)));
        } else if reflow && let Some(row) = previous {
            area = area.vertical_scroll_offset(heights.top(row));
        } else if grid.jumping {
            area = area.vertical_scroll_offset(navigator.offset.unwrap_or_default().y);
        }
        let mut expand = None;
        let rendered = area.show_viewport(ui, |ui, viewport| {
            let start = heights.at(viewport.top());
            let end = (start + heights.span(viewport.height())).min(rows.len());
            heights.measure(start..end, |i| {
                measure(ui, grid, diff, rows.row(i), &palette)
            });
            ui.set_height(heights.total());
            ui.set_min_width(grid.width);
            ui.add_space(heights.top(start));
            ui.skip_ahead_auto_ids(start);
            for pos in start..end {
                if heights.top(pos) > viewport.bottom() {
                    break;
                }
                let (rect, _) =
                    ui.allocate_exact_size(vec2(grid.width, heights.height(pos)), Sense::hover());
                if let Some(first) =
                    self.paint_source_row(ui, grid, (rect, rows.row(pos)), diff, navigator)
                {
                    expand = Some(first);
                }
            }
        });
        navigator.offset = Some(rendered.state.offset);
        let top = heights.at(rendered.state.offset.y);
        navigator.wrapped_top = Some((top, rendered.state.offset.y - heights.top(top)));
        rows.wrapped = heights;
        if let Some(start) = expand {
            rows.expand_at(start);
            ui.ctx().request_discard("reveal wrapped context");
        }
    }
}
