use super::theme;
use crate::domain::LineRange;
use crate::window_ipc::PreviewAction;
use eframe::egui::Button;
use eframe::egui::Key;
use eframe::egui::Modifiers;
use eframe::egui::RichText;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use std::mem;

#[derive(Debug, Default)]
pub(super) struct ReferenceJump {
    input: Option<String>,
    focus: bool,
}

impl ReferenceJump {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        lines: Option<LineRange>,
        error: &mut Option<String>,
    ) -> Option<PreviewAction> {
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::G)) {
            self.open();
        }
        if self.input.is_some() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.input = None;
            *error = None;
        }
        if let Some(text) = &mut self.input {
            let field = ui.add(
                TextEdit::singleline(text)
                    .hint_text("12 or 12–15")
                    .desired_width(117.)
                    .char_limit(24),
            );
            if mem::take(&mut self.focus) {
                field.request_focus();
            } else if field.lost_focus() {
                let typed = self.input.take()?;
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    if let Some(range) = parse(&typed) {
                        return Some(PreviewAction::GoTo(range));
                    }
                    *error = Some("Enter a line or range, such as 12 or 12–15.".into());
                    self.input = Some(typed);
                    self.focus = true;
                }
            }
        } else {
            let label = lines.map_or_else(
                || "Go to line".to_owned(),
                |range| {
                    if range.start_line == range.end_line {
                        format!("L{}", range.start_line)
                    } else {
                        format!("L{}–{}", range.start_line, range.end_line)
                    }
                },
            );
            let accent = theme::palette(ui).accent_color();
            if ui
                .add(Button::new(RichText::new(label).color(accent).monospace()))
                .on_hover_text("Go to a line or range in this reference   Ctrl+G")
                .clicked()
            {
                self.open();
            }
        }
        None
    }

    fn open(&mut self) {
        self.input = Some(String::new());
        self.focus = true;
    }
}

fn parse(text: &str) -> Option<LineRange> {
    let text = text.trim().trim_start_matches('#');
    let number = |value: &str| {
        let value = value.trim();
        value.strip_prefix('L').unwrap_or(value).parse().ok()
    };
    let (first, last) = text.split_once(['-', '–']).unwrap_or((text, text));
    LineRange::new(number(first)?, number(last)?).ok()
}

#[test]
fn accepts_source_and_permalink_ranges() {
    assert_eq!(parse(" 11 "), LineRange::new(11, 11).ok());
    for text in ["12–15", "12-15", "#L12-L15", " L12 - L15 "] {
        assert_eq!(parse(text), LineRange::new(12, 15).ok());
    }
    for text in ["", "5-", "0", "4-2", "-6", "33-34-35"] {
        assert_eq!(parse(text), None);
    }
}
