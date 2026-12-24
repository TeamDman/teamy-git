use super::theme;
use crate::store::ViewSplitRatios;
use eframe::egui::CursorIcon;
use eframe::egui::Id;
use eframe::egui::Rect;
use eframe::egui::Sense;
use eframe::egui::Stroke;
use eframe::egui::Ui;
use std::ops::RangeInclusive;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum PaneDivider {
    #[cfg(test)]
    Explorer,
    #[cfg(test)]
    Drafts,
    Source,
}

impl PaneDivider {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Keep JSON ratios precise and convert to egui coordinates only for layout."
    )]
    pub fn ratio(self, ratios: ViewSplitRatios) -> f32 {
        let preferred = match self {
            #[cfg(test)]
            Self::Explorer => ratios.explorer_ratio,
            #[cfg(test)]
            Self::Drafts => ratios.comments_ratio,
            Self::Source => ratios.source_ratio,
        };
        preferred as f32
    }

    pub fn stacked(area: Rect) -> bool {
        area.width() < 720.
    }

    /// Resolve the preferred share in the available space. A temporarily
    /// narrow window can clamp it without overwriting the saved layout.
    /// Only the completed drag or an explicit reset can produce a write.
    pub fn size(
        self,
        ui: &mut Ui,
        key: Id,
        area: Rect,
        ratio: f32,
        bounds: RangeInclusive<f32>,
    ) -> (f32, Option<u8>) {
        let stacked = self == Self::Source && Self::stacked(area);
        let axis = usize::from(stacked);
        let extent = area.size()[axis].max(1.);
        let size = |value: f32| (extent * value).clamp(*bounds.start(), *bounds.end());
        #[cfg(test)]
        let reverse = self == Self::Drafts;
        #[cfg(not(test))]
        let reverse = false;
        let edge = |value: f32| {
            if reverse {
                area.max[axis] - value
            } else {
                area.min[axis] + value
            }
        };
        let at = edge(size(ratio));
        let mut hit = area;
        hit.min[axis] = at - 5.;
        hit.max[axis] = at + 5.;
        let cursor = if stacked {
            CursorIcon::ResizeVertical
        } else {
            CursorIcon::ResizeHorizontal
        };
        let response = ui
            .interact(
                hit,
                key.with(("resize", self, axis)),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(cursor)
            .on_hover_text("Drag to resize. Double-click to reset.");
        let mut update = None;
        let mut shown = size(ratio);
        if ui.is_enabled() && response.double_clicked() {
            let reset = self.ratio(ViewSplitRatios::default());
            shown = size(reset);
            update = Some(Self::percent(reset));
        } else if ui.is_enabled()
            && (response.dragged() || response.drag_stopped())
            && let Some(pointer) = response.interact_pointer_pos()
        {
            // Calculate from the fixed outer edge so a drag can cross the rail
            // without reversing direction or accumulating rounding errors.
            let distance = if reverse {
                area.max[axis] - pointer[axis]
            } else {
                pointer[axis] - area.min[axis]
            };
            shown = distance.clamp(*bounds.start(), *bounds.end());
            if response.drag_stopped() {
                update = Some(Self::percent(shown / extent));
            }
        }
        let active = response.hovered() || response.dragged();
        if active || self == Self::Source {
            let palette = theme::palette(ui);
            let stroke = if active {
                Stroke::new(2., palette.accent_color())
            } else {
                Stroke::new(1., palette.outline_color())
            };
            let divider = edge(shown).round();
            if stacked {
                ui.painter().hline(area.x_range(), divider, stroke);
            } else {
                ui.painter().vline(divider, area.y_range(), stroke);
            }
        }
        (shown, update.filter(|n| *n != Self::percent(ratio)))
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Pane shares are bounded positive percentages, rounded to a whole point."
    )]
    fn percent(ratio: f32) -> u8 {
        (ratio * 100.).round().clamp(0., 100.) as u8
    }
}
