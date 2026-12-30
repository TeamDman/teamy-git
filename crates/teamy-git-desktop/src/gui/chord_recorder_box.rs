use super::keycap_pills;
use super::theme;
use eframe::egui::CornerRadius;
use eframe::egui::Frame;
use eframe::egui::Margin;
use eframe::egui::RichText;
use eframe::egui::Stroke;
use eframe::egui::Ui;
use teamy_git_review::hotkeys::KeySequenceRecorder;

/// Reusable live key-sequence recording box, decoupled from application action catalogs.
///
/// Renders the recording state indicator, recorded keycap pills (`[Ctrl+K] [Ctrl+S]`),
/// live held-modifier preview (`[Ctrl+Shift+…]`), and clear prompt when awaiting input.
pub(super) fn show_chord_recorder_box(ui: &mut Ui, recorder: &KeySequenceRecorder) {
    let palette = theme::palette(ui);
    let recording = recorder.is_recording();
    let border_color = if recording {
        palette.accent_color()
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke.color
    };
    let fill = if recording {
        palette.accent_color().gamma_multiply(0.06)
    } else {
        ui.visuals().faint_bg_color
    };
    Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(if recording { 1.5 } else { 1.0 }, border_color))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let status_text = match (recording, recorder.sequence()) {
                (true, None) => "Recording — press a key combination or 2-key chord",
                (true, Some(_)) => "Recording — press a 2nd key for a chord, or click Save",
                (false, Some(_)) => "Chord recorded (2 of 2 strokes) — click Save or press Enter",
                (false, None) => "Recording paused",
            };
            let status = if recording {
                RichText::new(status_text)
                    .size(12.5)
                    .strong()
                    .color(palette.accent_color())
            } else {
                RichText::new(status_text).size(12.5).weak()
            };
            ui.label(status);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let held = recorder.held_modifiers();
                if let Some(sequence) = recorder.sequence() {
                    keycap_pills::show_key_stroke_pill(ui, sequence.first(), false);
                    if let Some(second) = sequence.second() {
                        keycap_pills::show_key_stroke_pill(ui, second, false);
                    } else if recording {
                        if held.is_empty() {
                            ui.label(RichText::new("+ optional 2nd key").weak().size(13.0));
                        } else {
                            keycap_pills::show_modifier_preview_pill(ui, held, false);
                        }
                    }
                } else if held.is_empty() {
                    ui.label(RichText::new("Waiting for keystroke…").weak().size(14.0));
                } else {
                    keycap_pills::show_modifier_preview_pill(ui, held, false);
                }
            });
        });
}
