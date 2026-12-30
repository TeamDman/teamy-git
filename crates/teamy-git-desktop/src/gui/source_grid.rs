use super::theme;
use crate::document::SourceDiff;
use crate::domain::DiffLayout;
use crate::domain::DiffSide;
use eframe::egui::Align2;
use eframe::egui::FontId;
use eframe::egui::Rect;
use eframe::egui::Sense;
use eframe::egui::Stroke;
use eframe::egui::Ui;
use eframe::egui::WidgetInfo;
use eframe::egui::WidgetType;
use eframe::egui::pos2;
use eframe::egui::vec2;

/// Both columns share a single scroll area. Only the text translates
/// horizontally. Keep the gutters, gap buttons and divider in the viewport.
#[derive(Clone, Copy)]
pub(super) struct SourceGrid {
    pub left: f32,
    pub pane: f32,
    pub viewport: f32,
    pub column: f32,
    pub height: f32,
    pub font_size: f32,
    pub gutter: f32,
    pub width: f32,
    pub advance: f32,
    pub wrap: bool,
    pub jumping: bool,
}

impl SourceGrid {
    #[expect(
        clippy::cast_precision_loss,
        reason = "Only screen coordinates use floating point"
    )]
    pub fn new(
        ui: &mut Ui,
        diff: &SourceDiff,
        layout: DiffLayout,
        font: &FontId,
        jumping: bool,
        wrap: bool,
    ) -> Self {
        let (advance, height) = ui.fonts_mut(|fonts| {
            (
                fonts.glyph_width(font, '0'),
                fonts.row_height(font).ceil() + 4.,
            )
        });
        let viewport = ui.available_width().max(2.);
        let compact = viewport < 520.;
        let digits = diff
            .lines
            .len()
            .to_string()
            .len()
            .max(if compact { 2 } else { 3 });
        let column = (digits as f32 + if compact { 0.35 } else { 1. }) * advance;
        let (pane, gutter) = match layout {
            DiffLayout::Unified => (viewport, column * 2. + 32.),
            DiffLayout::Split => (viewport * 0.5, column + 26.),
        };
        let width = if wrap {
            viewport
        } else {
            viewport + (gutter + advance * (diff.max_columns as f32 + 3.) - pane).max(0.)
        };
        let left = ui.next_widget_position().x;
        Self {
            left,
            pane,
            viewport,
            column,
            height,
            font_size: font.size,
            gutter,
            width,
            advance,
            wrap,
            jumping,
        }
    }

    pub fn wrap_width(self) -> f32 {
        (self.pane - self.gutter - 10.).max(self.advance)
    }

    pub fn header(self, ui: &mut Ui, counts: [usize; 2], labels: [&str; 2]) {
        let palette = theme::palette(ui);
        let (rect, _) = ui.allocate_exact_size(vec2(self.viewport, 26.), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, 3., palette.surface_color());
        for (i, name, n) in [
            (0., labels[0], counts[0]),
            (self.pane, labels[1], counts[1]),
        ] {
            let area = Rect::from_min_size(rect.min + vec2(i, 0.), vec2(self.pane, rect.height()));
            let painter = painter.with_clip_rect(area.intersect(ui.clip_rect()));
            painter.text(
                area.left_center() + vec2(9., 0.),
                Align2::LEFT_CENTER,
                name,
                FontId::new(13., theme::heading_family()),
                palette.text_color(),
            );
            if self.pane > 142. {
                let label = if n == 1 {
                    "1 line".to_owned()
                } else {
                    format!("{n} lines")
                };
                painter.text(
                    area.right_center() - vec2(11., 0.),
                    Align2::RIGHT_CENTER,
                    label,
                    FontId::proportional(12.),
                    palette.muted_color(),
                );
            }
        }
        painter.vline(
            rect.left() + self.pane,
            rect.y_range(),
            Stroke::new(1., palette.outline_color()),
        );
    }

    pub fn bounds(self, row: Rect, side: Option<DiffSide>) -> (Rect, Rect) {
        let start = if side == Some(DiffSide::Head) {
            self.pane
        } else {
            0.
        };
        let clip = Rect::from_min_size(
            pos2(self.left + start, row.top()),
            vec2(self.pane, row.height()),
        );
        let text = Rect::from_min_max(
            row.min + vec2(start + self.gutter, 2.),
            pos2(
                if self.wrap {
                    clip.left() + self.gutter + self.wrap_width()
                } else {
                    row.left() + start + self.pane + self.width - self.viewport
                },
                row.bottom(),
            ),
        );
        (clip, text)
    }

    pub fn gap(
        self,
        ui: &mut Ui,
        row: Rect,
        diff: &SourceDiff,
        start: usize,
        end: usize,
        side: &str,
    ) -> bool {
        let rect =
            Rect::from_min_size(pos2(self.left, row.top()), vec2(self.viewport, self.height));
        let response = ui.interact(
            rect,
            ui.make_persistent_id(("unchanged", start)),
            Sense::click(),
        );
        let n = end - start;
        let label = if n == 1 {
            "Show 1 unchanged line".to_owned()
        } else {
            format!("Show {n} unchanged lines")
        };
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), &label));
        let palette = theme::palette(ui);
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            0.,
            if response.hovered() || response.has_focus() {
                palette.hover_color()
            } else {
                palette.surface_color()
            },
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(13.),
            palette.accent_color(),
        );
        let a = diff.lines[start].head_line.unwrap_or_default();
        let b = diff.lines[end - 1].head_line.unwrap_or_default();
        let hint = if a == b {
            format!("{side} line {a}")
        } else {
            format!("{side} lines {a}–{b}")
        };
        if self.viewport > 510. {
            painter.text(
                rect.left_center() + vec2(9., 0.),
                Align2::LEFT_CENTER,
                &hint,
                FontId::monospace(12.),
                palette.muted_color(),
            );
        }
        response.on_hover_text(hint).clicked()
    }
}
