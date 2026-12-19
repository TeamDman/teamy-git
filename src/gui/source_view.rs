use super::ReviewBody;
use super::theme;
use crate::document::SourceDiff;
use crate::domain::DiffLine;
use crate::domain::LineEnding;
use eframe::egui::Align;
use eframe::egui::Align2;
use eframe::egui::Color32;
use eframe::egui::FontId;
use eframe::egui::Frame;
use eframe::egui::Rect;
use eframe::egui::ScrollArea;
use eframe::egui::Sense;
use eframe::egui::Stroke;
use eframe::egui::TextBuffer;
use eframe::egui::TextEdit;
use eframe::egui::TextFormat;
use eframe::egui::Ui;
use eframe::egui::UiBuilder;
use eframe::egui::pos2;
use eframe::egui::text::LayoutJob;
use eframe::egui::text_edit::TextEditOutput;
use eframe::egui::vec2;

const FONT_SIZE: f32 = 15.;
const REMOVED: Color32 = Color32::from_rgb(59, 33, 40);

impl ReviewBody<'_> {
    /// Allocate the scroll extent once, then lay out only the rows that can
    /// actually be seen. Fixed row heights keep both number columns aligned.
    #[expect(
        clippy::cast_precision_loss,
        reason = "Row indices and line widths map to screen coordinates only"
    )]
    pub(super) fn source(&mut self, ui: &mut Ui, diff: &SourceDiff) {
        if diff.base_text_unavailable {
            ui.colored_label(
                theme::WARNING,
                "The base is binary or invalid UTF-8. Showing head text only.",
            );
        }
        if diff.lines.is_empty() {
            ui.label(theme::secondary("This file is empty."));
            return;
        }
        let font = FontId::monospace(FONT_SIZE);
        let (advance, height) = ui.fonts_mut(|fonts| {
            (
                fonts.glyph_width(&font, '0'),
                fonts.row_height(&font).ceil() + 4.,
            )
        });
        let digits = diff.lines.len().to_string().len().max(3);
        let column = (digits as f32 + 1.) * advance;
        let gutter = column * 2. + 32.;
        let width = ui
            .available_width()
            .max(gutter + advance * (diff.max_columns as f32 + 3.));
        let mut area = ScrollArea::both()
            .auto_shrink([false, false])
            .id_salt("source-rows");
        if let Some(id) = self.jump.take()
            && let Some(draft) = self.drafts.iter().find(|d| d.draft_id == id)
            && let Some(i) = diff.lines.iter().position(|line| {
                line.head_bytes
                    .is_some_and(|bytes| bytes.overlaps(&draft.byte_range))
            })
        {
            area = area.vertical_scroll_offset(
                ((i as f32 + 0.5) * height - ui.available_height() / 2.).max(0.),
            );
        }
        ui.spacing_mut().item_spacing.y = 0.;
        area.show_rows(ui, height, diff.lines.len(), |ui, visible| {
            ui.set_min_width(width);
            for i in visible {
                let line = &diff.lines[i];
                let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                Self::gutter(ui, line, rect, column);
                let text_rect = Rect::from_min_max(rect.min + vec2(gutter, 2.), rect.max);
                let mut cell = ui.new_child(UiBuilder::new().id_salt(i).max_rect(text_rect));
                let output = self.source_text(&mut cell, line);
                ui.expand_to_include_x(cell.min_rect().right());
                if output.response.has_focus()
                    && let Some(range) = output.cursor_range
                {
                    self.selection = line.head_line.map(|n| {
                        let chars = range.as_sorted_char_range();
                        (n - 1, chars.start.0..chars.end.0)
                    });
                    if line.head_line.is_none() {
                        // Removed lines are selectable for copying. They never
                        // inherit an earlier selection's head anchor.
                        self.selection = Some((0, 0..0));
                    }
                }
            }
        });
    }

    fn gutter(ui: &Ui, line: &DiffLine, rect: Rect, column: f32) {
        let (sign, accent, fill) = match (line.base_line, line.head_line) {
            (_, None) => ("−", theme::ERROR, REMOVED),
            (None, _) => ("+", theme::ADDED, theme::ADDED_FILL),
            _ => ("", theme::MUTED, Color32::TRANSPARENT),
        };
        let painter = ui.painter();
        if line.is_change() {
            painter.rect_filled(rect, 0., fill);
            painter.line_segment(
                [rect.left_top(), rect.left_bottom()],
                Stroke::new(3., accent),
            );
        }
        let y = rect.center().y;
        let x = rect.left() + 4.;
        let label = |at, text: String, color| {
            painter.text(
                pos2(at, y),
                Align2::RIGHT_CENTER,
                text,
                FontId::monospace(13.),
                color,
            )
        };
        if let Some(n) = line.base_line {
            label(x + column, n.to_string(), theme::MUTED);
        }
        if let Some(n) = line.head_line {
            label(x + 2. * column, n.to_string(), theme::MUTED);
        }
        label(x + 2. * column + 18., sign.into(), accent);
    }

    fn source_text(&self, ui: &mut Ui, line: &DiffLine) -> TextEditOutput {
        let tint = if line.head_line.is_some() {
            theme::TEXT
        } else {
            Color32::from_rgb(248, 190, 191)
        };
        let content = line.text.as_str();
        let mut layout = |ui: &Ui, _: &dyn TextBuffer, _width: f32| {
            let mut job = LayoutJob::default();
            let mut format = TextFormat::simple(FontId::monospace(FONT_SIZE), tint);
            let mut cursor = 0;
            if let Some(bytes) = line.head_bytes {
                let mut marked: Vec<_> = self
                    .drafts
                    .iter()
                    .filter(|d| bytes.overlaps(&d.byte_range))
                    .map(|d| d.byte_range)
                    .collect();
                marked.sort_by_key(|range| range.start);
                for range in marked {
                    let start = range.start.saturating_sub(bytes.start).max(cursor);
                    let end = range.end.min(bytes.end) - bytes.start;
                    if end <= start
                        || !content.is_char_boundary(start)
                        || !content.is_char_boundary(end)
                    {
                        continue;
                    }
                    job.append(&content[cursor..start], 0., format.clone());
                    format.underline = Stroke::new(2., theme::WARNING);
                    job.append(&content[start..end], 0., format.clone());
                    format.underline = Stroke::NONE;
                    cursor = end;
                }
            }
            job.append(&content[cursor..], 0., format);
            ui.fonts_mut(|fonts| fonts.layout_job(job))
        };
        let mut text = content;
        let output = TextEdit::singleline(&mut text)
            .id(ui.make_persistent_id("source-text"))
            .frame(Frame::NONE)
            .margin(0)
            .clip_text(false)
            .desired_width(f32::INFINITY)
            .vertical_align(Align::Center)
            .font(FontId::monospace(FONT_SIZE))
            .layouter(&mut layout)
            .show(ui);
        if line.ending == LineEnding::Missing {
            let at = output.galley_pos + vec2(output.galley.size().x + 10., 0.);
            let label = ui.painter().text(
                at,
                Align2::LEFT_TOP,
                "No newline",
                FontId::proportional(12.),
                theme::WARNING,
            );
            ui.expand_to_include_rect(label);
        }
        output
    }
}
