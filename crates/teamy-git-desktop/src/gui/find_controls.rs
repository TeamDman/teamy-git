use super::FindBar;
use super::ReviewWindowState;
use super::theme;
use crate::window_ipc::FindAction as Action;
use eframe::egui::Button;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Margin;
use eframe::egui::Modifiers;
use eframe::egui::Panel;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::text::CCursorRange;
use std::mem;

impl ReviewWindowState {
    pub(super) fn show_find(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        let Some(bar) = &mut self.find_bar else {
            return;
        };
        let palette = theme::palette(ui);
        let action = Panel::top("find-current")
            .frame(
                Frame::new()
                    .fill(palette.sidebar_color())
                    .inner_margin(Margin::symmetric(18, 7)),
            )
            .show(ui, |ui| ui.horizontal(|ui| bar.controls(ui)).inner)
            .inner;
        if let Some(action) = action
            && let Err(error) = self.find(action)
        {
            *notice = Some(error.to_string());
        }
    }
}

impl FindBar {
    fn controls(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut options = self.options.clone();
        let mut action = None;
        let shortcut = |key| ui.is_enabled() && ui.input(|i| i.key_pressed(key));
        let enter = shortcut(Key::Enter);
        let escape = shortcut(Key::Escape);
        let width = ui.available_width();
        if width > 730. {
            ui.label(theme::secondary(if self.rendered {
                "Find in preview"
            } else {
                "Find in diff"
            }));
        }
        let field = TextEdit::singleline(&mut options.text)
            .id_salt("find-query")
            .hint_text("Find in this file")
            .desired_width((ui.available_width() - 402.).clamp(110., 500.))
            .char_limit(1024)
            .margin(7)
            .show(ui);
        let response = &field.response;
        if mem::take(&mut self.focus) {
            response.request_focus();
            let mut state = field.state;
            state
                .cursor
                .set_char_range(Some(CCursorRange::select_all(&field.galley)));
            state.store(ui.ctx(), response.id);
        }
        let has_hits = !self.hits.is_empty();
        if response.lost_focus() && enter {
            if has_hits {
                action = Some(if ui.input(|i| i.modifiers.shift) {
                    Action::Previous
                } else {
                    Action::Next
                });
            }
            response.request_focus();
        }
        ui.toggle_value(&mut options.case_sensitive, "Aa")
            .on_hover_text("Match case");
        ui.toggle_value(&mut options.whole_word, "Word")
            .on_hover_text("Match a whole identifier");
        let summary = if self.options.text.is_empty() {
            "Type to find".to_owned()
        } else if has_hits {
            format!(
                "{} of {}{}",
                self.current + 1,
                self.hits.len(),
                if self.truncated { "+" } else { "" }
            )
        } else {
            "No matches".to_owned()
        };
        ui.label(theme::secondary(summary)).on_hover_text(
            "Matches follow reading order. Narrow the phrase for more than 100,000 matches.",
        );
        for (label, tip, request) in [
            (
                "↑",
                super::keybinding::hint(ui, super::UiAction::PreviousMatch, "Previous match"),
                Action::Previous,
            ),
            (
                "↓",
                super::keybinding::hint(ui, super::UiAction::NextMatch, "Next match"),
                Action::Next,
            ),
        ] {
            if ui
                .add_enabled(has_hits, Button::new(label))
                .on_hover_text(tip)
                .clicked()
            {
                action = Some(request);
            }
        }
        if ui.button("×").on_hover_text("Close find   Esc").clicked()
            || (escape && (response.lost_focus() || !ui.ctx().text_edit_focused()))
        {
            ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            return Some(Action::Dismiss);
        }
        if options != self.options {
            if options.text.is_empty() {
                self.options = options;
                self.current = 0;
                self.truncated = false;
                self.hits.clear();
                return None;
            }
            return Some(Action::Search(options));
        }
        action
    }
}

#[test]
fn enter_keeps_focus_for_the_next_match_and_escape_dismisses() {
    use crate::document::FindPattern;
    use crate::domain::FindOptions;
    use eframe::egui::Context;
    use eframe::egui::Event;
    use eframe::egui::RawInput;
    let ctx = Context::default();
    theme::configure(&ctx);
    let options = FindOptions {
        text: "x".into(),
        ..FindOptions::default()
    };
    let hits = FindPattern::new(&options).unwrap().hits(0, "x x").collect();
    let mut bar = FindBar {
        options,
        hits,
        focus: true,
        ..FindBar::default()
    };
    let mut actions = vec![];
    for key in [
        None,
        None,
        Some((Key::Enter, false)),
        None,
        Some((Key::Enter, true)),
        None,
        Some((Key::Escape, false)),
    ] {
        let modifiers = if key.is_some_and(|(_, shift)| shift) {
            Modifiers::SHIFT
        } else {
            Modifiers::NONE
        };
        let mut events = vec![Event::ModifiersChanged(modifiers)];
        events.extend(key.into_iter().flat_map(|(key, _)| {
            [true, false].map(move |pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            })
        }));
        ctx.run_ui(
            RawInput {
                events,
                ..RawInput::default()
            },
            |ui| {
                if let Some(action) = ui.horizontal(|ui| bar.controls(ui)).inner {
                    actions.push(action);
                }
            },
        )
        .textures_delta
        .clear();
    }
    assert_eq!(actions, [Action::Next, Action::Previous, Action::Dismiss]);
}
