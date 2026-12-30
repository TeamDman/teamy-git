use super::theme;
use eframe::egui::CornerRadius;
use eframe::egui::Frame;
use eframe::egui::Margin;
use eframe::egui::RichText;
use eframe::egui::Stroke;
use eframe::egui::Ui;
use teamy_git_review::hotkeys::KeyModifiersState;
use teamy_git_review::hotkeys::KeySequence;
use teamy_git_review::hotkeys::KeyStroke;

fn pill_frame(ui: &Ui, accent: bool, compact: bool) -> Frame {
    let palette = theme::palette(ui);
    let (fill, stroke) = if accent {
        (
            palette.accent_color().gamma_multiply(0.16),
            Stroke::new(1.0, palette.accent_color()),
        )
    } else {
        (
            ui.visuals().faint_bg_color,
            Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
        )
    };
    let margin = if compact {
        Margin::symmetric(6, 1)
    } else {
        Margin::symmetric(9, 4)
    };
    Frame::NONE
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(margin)
}

fn show_pill_text(ui: &mut Ui, text: &str, accent: bool, compact: bool) {
    let size = if compact { 12.5 } else { 14.0 };
    pill_frame(ui, accent, compact).show(ui, |ui| {
        let mut rich = RichText::new(text).monospace().strong().size(size);
        if accent {
            rich = rich.color(theme::palette(ui).accent_color());
        }
        ui.label(rich);
    });
}

/// Render one [`KeyStroke`] as a crisp keycap pill (for example `[Ctrl+K]`).
pub(super) fn show_key_stroke_pill(ui: &mut Ui, stroke: KeyStroke, compact: bool) {
    show_pill_text(ui, &stroke.to_string(), false, compact);
}

/// Render a single-stroke shortcut or two-stroke chord as adjacent keycap pills
/// (for example `[Ctrl+K]` `[Ctrl+S]`).
pub(super) fn show_key_sequence_pills(ui: &mut Ui, sequence: KeySequence, compact: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = if compact { 4.0 } else { 6.0 };
        show_key_stroke_pill(ui, sequence.first(), compact);
        if let Some(second) = sequence.second() {
            show_key_stroke_pill(ui, second, compact);
        }
    });
}

/// Render live held modifiers (for example `[Ctrl+Shift+…]`) without committing a stroke.
pub(super) fn show_modifier_preview_pill(ui: &mut Ui, modifiers: KeyModifiersState, compact: bool) {
    if let Some(label) = modifiers.preview_label() {
        show_pill_text(ui, &label, true, compact);
    }
}

/// Render a serialized shortcut column value as keycap pills or muted `Unbound`.
pub(super) fn show_shortcut_cell(ui: &mut Ui, shortcut: &str) {
    if shortcut == "Unbound" {
        ui.label(RichText::new("Unbound").weak().italics());
    } else if let Ok(sequence) = shortcut.parse::<KeySequence>() {
        show_key_sequence_pills(ui, sequence, true);
    } else {
        ui.label(RichText::new(shortcut).monospace().strong());
    }
}
