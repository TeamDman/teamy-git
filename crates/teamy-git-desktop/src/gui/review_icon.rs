use super::theme;
use eframe::egui::Atom;
use eframe::egui::Button;
use eframe::egui::Color32;
use eframe::egui::Id;
use eframe::egui::Painter;
use eframe::egui::Pos2;
use eframe::egui::Rect;
use eframe::egui::Response;
use eframe::egui::Sense;
use eframe::egui::Stroke;
use eframe::egui::StrokeKind;
use eframe::egui::Ui;
use eframe::egui::vec2;

#[derive(Clone, Copy, Debug)]
pub(super) enum ReviewIcon {
    #[cfg(test)]
    Search,
    Branch,
    Pull,
    Folder,
    Archive,
    File,
    History,
    #[expect(
        dead_code,
        reason = "Retained read-only icon glyph while PortalShell status bar displays read-only state"
    )]
    Lock,
    Check,
}

impl ReviewIcon {
    pub(super) fn paint(self, painter: &Painter, rect: Rect, color: Color32) {
        let scale = rect.width() / 24.;
        let p = |x, y| rect.min + vec2(x, y) * scale;
        let line = Stroke::new(scale * 1.9, color);
        let path = |points: &[Pos2]| {
            for pair in points.windows(2) {
                painter.line_segment([pair[0], pair[1]], line);
            }
        };
        let node = |x, y| painter.circle_stroke(p(x, y), scale * 2.4, line);
        match self {
            #[cfg(test)]
            Self::Search => {
                painter.circle_stroke(p(10., 10.), 6.7 * scale, line);
                path(&[p(15., 15.), p(21., 21.)]);
            }
            Self::Check => path(&[p(4., 12.), p(10., 18.), p(21., 6.)]),
            Self::Branch => {
                path(&[p(6., 7.), p(6., 17.)]);
                path(&[p(6., 16.), p(9., 13.), p(15., 12.), p(18., 9.), p(18., 7.)]);
                node(6., 4.5);
                node(18., 4.5);
                node(6., 19.5);
            }
            Self::Pull => {
                node(5., 4.5);
                node(5., 19.5);
                node(19., 19.5);
                path(&[p(5., 7.), p(5., 17.)]);
                path(&[p(12., 5.), p(16., 5.), p(19., 8.), p(19., 17.)]);
                path(&[p(15., 2.), p(12., 5.), p(15., 8.)]);
            }
            Self::Archive => {
                painter.rect_stroke(
                    Rect::from_min_max(p(2., 3.), p(22., 8.)),
                    1.,
                    line,
                    StrokeKind::Middle,
                );
                path(&[p(4., 8.), p(4., 20.), p(20., 20.), p(20., 8.)]);
                path(&[p(9., 12.), p(15., 12.)]);
            }
            Self::File => {
                path(&[
                    p(5., 2.),
                    p(14., 2.),
                    p(19., 7.),
                    p(19., 22.),
                    p(5., 22.),
                    p(5., 2.),
                ]);
                path(&[p(14., 2.), p(14., 7.), p(19., 7.)]);
                path(&[p(8., 12.), p(16., 12.)]);
                path(&[p(8., 16.), p(14., 16.)]);
            }
            Self::Folder => {
                path(&[
                    p(3., 19.),
                    p(2., 18.),
                    p(2., 6.),
                    p(3., 5.),
                    p(9., 5.),
                    p(12., 8.),
                    p(21., 8.),
                    p(22., 9.),
                    p(22., 18.),
                    p(21., 19.),
                    p(3., 19.),
                ]);
            }
            Self::History => {
                painter.circle_stroke(p(12., 12.), 9. * scale, line);
                path(&[p(12., 6.), p(12., 12.), p(16., 14.)]);
            }
            Self::Lock => {
                painter.rect_stroke(
                    Rect::from_min_max(p(4., 10.), p(20., 21.)),
                    2.,
                    line,
                    StrokeKind::Middle,
                );
                path(&[
                    p(7., 10.),
                    p(7., 6.),
                    p(9., 3.),
                    p(15., 3.),
                    p(17., 6.),
                    p(17., 10.),
                ]);
                path(&[p(12., 14.), p(12., 17.)]);
            }
        }
    }

    #[cfg(test)]
    pub fn button(self, ui: &mut Ui, hint: &str) -> Response {
        let palette = theme::palette(ui);
        let icon = Id::new(hint);
        let response = Button::new(Atom::custom(icon, [18., 18.]))
            .frame_when_inactive(false)
            .atom_ui(ui);
        if let Some(rect) = response.rect(icon) {
            let color = if response.response.hovered() {
                palette.accent_color()
            } else {
                palette.muted_color()
            };
            self.paint(ui.painter(), rect, color);
        }
        response.response.on_hover_text(hint)
    }

    pub fn inline(self, ui: &mut Ui, size: f32, color: Color32) {
        let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
        self.paint(ui.painter(), rect, color);
    }

    pub fn brand(ui: &mut Ui) {
        let palette = theme::palette(ui);
        let (rect, _) = ui.allocate_exact_size(vec2(36., 36.), Sense::hover());
        ui.painter().rect_filled(rect, 10., palette.accent_color());
        Self::Branch.paint(ui.painter(), rect.shrink(5.5), palette.accent_ink_color());
    }

    pub fn tab(self, ui: &mut Ui, text: &str, width: f32, selected: bool) -> Response {
        let palette = theme::palette(ui);
        let icon = Id::new(text);
        let color = if selected {
            palette.accent_color()
        } else {
            palette.text_color()
        };
        let mut button = Button::new((
            Atom::custom(icon, [20., 20.]),
            theme::title(text, 15.).color(color),
        ))
        .min_size(vec2(width, if theme::compact(ui) { 40. } else { 50. }))
        .selected(selected);
        if selected {
            button = button
                .fill(palette.selected_color())
                .stroke(Stroke::new(1.3, palette.accent_color()));
        }
        let response = button.atom_ui(ui);
        if let Some(rect) = response.rect(icon) {
            self.paint(ui.painter(), rect, color);
        }
        response.response
    }
}
