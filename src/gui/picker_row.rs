use super::theme;
use eframe::egui::Align;
use eframe::egui::Color32;
use eframe::egui::Frame;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Margin;
use eframe::egui::Sense;
use eframe::egui::Ui;
use eframe::egui::WidgetInfo;
use eframe::egui::WidgetText;
use eframe::egui::WidgetType;

#[derive(Debug)]
pub(super) struct PickerRow<'a> {
    pub number: usize,
    pub kind: &'a str,
    pub title: &'a str,
    pub detail: &'a str,
    pub location: &'a str,
    pub tip: &'a str,
}

impl PickerRow<'_> {
    pub const HEIGHT: f32 = 58.;

    pub fn show(self, ui: &mut Ui, selected: bool) -> bool {
        let detail = theme::secondary(self.detail).size(13.);
        self.styled(ui, selected, theme::ACCENT, detail.into())
    }

    pub fn styled(
        self,
        ui: &mut Ui,
        selected: bool,
        kind_color: Color32,
        caption: WidgetText,
    ) -> bool {
        let Self {
            number,
            kind,
            title,
            location,
            tip,
            ..
        } = self;
        let mut card = Frame::new()
            .corner_radius(5)
            .inner_margin(Margin::symmetric(10, 6))
            .begin(ui);
        let inner = &mut card.content_ui;
        inner.set_width(inner.available_width());
        inner.spacing_mut().interact_size.y = 20.;
        inner.spacing_mut().item_spacing.y = 2.;
        inner.set_min_height(Self::HEIGHT - 12.);
        inner.horizontal(|ui| {
            ui.label(theme::secondary(format!("{number:>2}")).monospace());
            ui.label(theme::secondary(kind).color(kind_color));
            ui.add(Label::new(theme::title(title, 15.)).truncate());
        });
        inner.horizontal(|ui| {
            ui.add_space(25.);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(theme::secondary(location).size(13.));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(caption).truncate());
                });
            });
        });
        let response = card.allocate_space(ui).interact(Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::Button, ui.is_enabled(), selected, title)
        });
        card.frame.fill = if response.hovered() || response.has_focus() {
            theme::HOVER
        } else if selected {
            theme::SELECTED
        } else {
            theme::SURFACE
        };
        card.paint(ui);

        response.on_hover_text(tip).clicked()
    }
}
