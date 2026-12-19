use super::theme;
use crate::domain::RenderMode as Mode;
use eframe::egui::Align;
use eframe::egui::ComboBox;
use eframe::egui::Layout;
use eframe::egui::Rect;
use eframe::egui::Sense;
use eframe::egui::Stroke;
use eframe::egui::Ui;
use eframe::egui::UiBuilder;

pub(super) fn alternate(mode: Mode, both: bool) -> Mode {
    if both && mode != Mode::SplitMarkdown {
        Mode::SplitMarkdown
    } else if !both && mode != Mode::PlainSource {
        Mode::PlainSource
    } else {
        Mode::RenderedMarkdown
    }
}

pub(super) fn choose(ui: &mut Ui, mode: Mode) -> Option<Mode> {
    let name = |value| match value {
        Mode::RenderedMarkdown => "Preview",
        Mode::PlainSource => "Source",
        Mode::SplitMarkdown => "Both",
    };
    let mut next = mode;
    ComboBox::from_id_salt("markdown-mode")
        .width(96.)
        .selected_text(name(mode))
        .show_ui(ui, |ui| {
            for choice in [
                Mode::RenderedMarkdown,
                Mode::PlainSource,
                Mode::SplitMarkdown,
            ] {
                ui.selectable_value(&mut next, choice, name(choice));
            }
        })
        .response
        .on_hover_text("Read the Markdown preview, its source, or both");
    (next != mode).then_some(next)
}

/// Keep the two scroll areas independent. Below the minimum reading width
/// put the preview below the source, including inside pinned references.
pub(super) fn split(ui: &mut Ui) -> [Ui; 2] {
    let (whole, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let mut source = whole;
    let mut preview = whole;
    let divider = Stroke::new(1., theme::OUTLINE);
    if whole.width() < 720. {
        let mid = whole.center().y.round();
        source.max.y = mid - 6.;
        preview.min.y = mid + 6.;
        ui.painter().hline(whole.x_range(), mid, divider);
    } else {
        let mid = whole.center().x.round();
        source.max.x = mid - 10.;
        preview.min.x = mid + 10.;
        ui.painter().vline(mid, whole.y_range(), divider);
    }
    [pane(ui, source, "Source"), pane(ui, preview, "Preview")]
}

fn pane(ui: &mut Ui, rect: Rect, title: &'static str) -> Ui {
    let mut pane = ui.new_child(
        UiBuilder::new()
            .id_salt(title)
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    pane.shrink_clip_rect(rect);
    if rect.height() > 175. {
        pane.label(theme::secondary(title).size(13.));
    }
    pane
}
