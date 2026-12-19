use super::PaneDivider;
use super::theme;
use crate::domain::RenderMode as Mode;
use eframe::egui::Align;
use eframe::egui::ComboBox;
use eframe::egui::Id;
use eframe::egui::Layout;
use eframe::egui::Rect;
use eframe::egui::Sense;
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
pub(super) fn split(ui: &mut Ui, key: Id, share: f32) -> ([Ui; 2], Option<u8>) {
    let (whole, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let mut source = whole;
    let mut preview = whole;
    let stacked = PaneDivider::stacked(whole);
    let axis = usize::from(stacked);
    let extent = whole.size()[axis].max(1.);
    let min = if stacked { 78. } else { 242. };
    let min = (extent * 0.25).max(min).min(extent * 0.5);
    let (amount, change) = PaneDivider::Source.size(ui, key, whole, share, min..=extent - min);
    let position = (whole.min[axis] + amount).round();
    let gap = if stacked { 6. } else { 10. };
    source.max[axis] = position - gap;
    preview.min[axis] = position + gap;
    (
        [pane(ui, source, "Source"), pane(ui, preview, "Preview")],
        change,
    )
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
