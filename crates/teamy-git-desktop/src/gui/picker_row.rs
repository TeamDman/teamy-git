use super::theme;
use eframe::egui::Align;
use eframe::egui::Color32;
use eframe::egui::FontId;
use eframe::egui::Frame;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Margin;
use eframe::egui::Sense;
use eframe::egui::Ui;
use eframe::egui::WidgetInfo;
use eframe::egui::WidgetText;
use eframe::egui::WidgetType;
use eframe::egui::text::LayoutJob;

#[derive(Debug)]
pub(super) struct PickerRow<'a> {
    /// One-based rank, or zero for rows with their own ID.
    pub number: usize,
    pub kind: &'a str,
    pub title: &'a str,
    pub detail: &'a str,
    pub location: &'a str,
    pub tip: &'a str,
}

impl PickerRow<'_> {
    pub const HEIGHT: f32 = 58.;
    pub const WRAPPED_HEIGHT: f32 = 70.;

    pub fn show(self, ui: &mut Ui, selected: bool) -> bool {
        let detail = theme::secondary(self.detail).size(13.);
        let accent = theme::palette(ui).accent_color();
        self.styled(ui, selected, accent, detail.into())
    }

    pub fn styled(
        self,
        ui: &mut Ui,
        selected: bool,
        kind_color: Color32,
        caption: WidgetText,
    ) -> bool {
        self.paint(ui, selected, kind_color, Some(caption))
    }

    pub fn wrapped(self, ui: &mut Ui, selected: bool) -> bool {
        let accent = theme::palette(ui).accent_color();
        self.paint(ui, selected, accent, None)
    }

    fn paint(
        self,
        ui: &mut Ui,
        selected: bool,
        kind_color: Color32,
        single_line: Option<WidgetText>,
    ) -> bool {
        let Self {
            number,
            kind,
            title,
            location,
            tip,
            detail,
        } = self;
        let palette = theme::palette(ui);
        let mut card = Frame::new()
            .corner_radius(5)
            .inner_margin(Margin::symmetric(10, 6))
            .begin(ui);
        let inner = &mut card.content_ui;
        inner.set_width(inner.available_width());
        inner.spacing_mut().interact_size.y = 20.;
        inner.spacing_mut().item_spacing.y = 2.;
        let height = if single_line.is_some() {
            Self::HEIGHT
        } else {
            Self::WRAPPED_HEIGHT
        };
        inner.set_min_height(height - 12.);
        inner.horizontal(|ui| {
            if number != 0 {
                ui.label(theme::secondary(format!("{number:>2}")).monospace());
            }
            ui.label(theme::secondary(kind).color(kind_color));
            let title = Label::new(theme::title(title, 15.)).truncate();
            if single_line.is_some() {
                ui.add(title);
            } else {
                detail_and_location(ui, title, location);
            }
        });
        inner.horizontal(|ui| {
            if let Some(caption) = single_line {
                if number != 0 {
                    ui.add_space(25.);
                }
                detail_and_location(ui, Label::new(caption).truncate(), location);
            } else {
                let compact = ui.available_width() < 390.;
                if !compact {
                    ui.add_space(25.);
                }
                let mut job = LayoutJob::simple(
                    detail.to_owned(),
                    FontId::proportional(13.),
                    palette.muted_color(),
                    ui.available_width().max(1.),
                );
                job.wrap.max_rows = 2;
                job.wrap.break_anywhere = compact;
                ui.add(Label::new(job).wrap());
            }
        });
        let response = card.allocate_space(ui).interact(Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::Button, ui.is_enabled(), selected, title)
        });
        card.frame.fill = if response.hovered() || response.has_focus() {
            palette.hover_color()
        } else if selected {
            palette.selected_color()
        } else {
            palette.surface_color()
        };
        card.paint(ui);

        response.on_hover_text(tip).clicked()
    }
}

fn detail_and_location(ui: &mut Ui, content: Label, location: &str) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.label(theme::secondary(location).size(13.));
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(content);
        });
    });
}
