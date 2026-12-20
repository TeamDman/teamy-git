use super::PickerList;
use crate::domain::ChoiceAction as Action;
use eframe::egui::FocusDirection;
use eframe::egui::Key;
use eframe::egui::Modifiers;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;
use eframe::egui::text::CCursor;
use eframe::egui::text::CCursorRange;
use std::fmt::Debug;
use std::hash::Hash;

/// Virtual result rows for the launcher. Indices refer to the unfiltered
/// source list, so choosing a filtered result never reinterprets its rank.
#[derive(Clone, Debug)]
pub(super) struct ChoiceList {
    pub query: String,
    pub indices: Vec<usize>,
    pub focus: bool,
    position: usize,
    page_rows: usize,
    reveal: bool,
}

impl ChoiceList {
    pub fn new(count: usize) -> Self {
        Self {
            query: String::new(),
            indices: (0..count).collect(),
            focus: true,
            position: 0,
            page_rows: 1,
            reveal: true,
        }
    }

    pub fn current(&self) -> Option<usize> {
        self.indices.get(self.position).copied()
    }

    pub fn number(&self) -> Option<usize> {
        self.current().map(|_| self.position + 1)
    }

    pub fn filter(&mut self, matches: impl Iterator<Item = usize>) {
        self.indices.clear();
        self.indices.extend(matches);
        self.select(0);
    }

    pub fn focus_match(&mut self, matches: impl Fn(usize) -> bool) -> bool {
        if let Some(position) = self.indices.iter().copied().position(matches) {
            self.select(position);
            true
        } else {
            false
        }
    }

    fn select(&mut self, position: usize) {
        self.position = position.min(self.indices.len().saturating_sub(1));
        self.reveal = true;
    }

    pub fn navigate(&mut self, action: Action) {
        self.select(match action {
            Action::First => 0,
            Action::Last => self.indices.len(),
            Action::Previous => self.position.saturating_sub(1),
            Action::Next => self.position.saturating_add(1),
            Action::PageUp => self.position.saturating_sub(self.page_rows),
            Action::PageDown => self.position.saturating_add(self.page_rows),
            _ => self.position,
        });
    }

    /// Keep the editor focused for incremental filtering during row navigation.
    pub fn search(&mut self, ui: &mut Ui, hint: &str) -> (bool, Option<Action>) {
        let id = ui.make_persistent_id("launcher-choices-filter");
        let mut action = None;
        let keys = ui.is_enabled()
            && (self.focus
                || ui.memory(|memory| memory.has_focus(id) || memory.focused().is_none()));
        if keys {
            if ui.input(|i| i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::ArrowDown)) {
                ui.memory_mut(|m| m.move_focus(FocusDirection::None));
            }
            ui.input_mut(|i| {
                for (modifiers, key, step) in [
                    (Modifiers::COMMAND, Key::Home, Action::First),
                    (Modifiers::COMMAND, Key::End, Action::Last),
                    (Modifiers::NONE, Key::PageDown, Action::PageDown),
                    (Modifiers::NONE, Key::PageUp, Action::PageUp),
                    (Modifiers::NONE, Key::ArrowDown, Action::Next),
                    (Modifiers::NONE, Key::ArrowUp, Action::Previous),
                ] {
                    if i.consume_key(modifiers, key) {
                        self.navigate(step);
                    }
                }
                if i.consume_key(Modifiers::NONE, Key::Enter) && self.current().is_some() {
                    action = Some(Action::Open);
                }
            });
        }
        let field = PickerList::query_field(ui, &mut self.query)
            .id(id)
            .margin(8)
            .desired_width(f32::INFINITY)
            .hint_text(hint)
            .show(ui);
        if self.focus && ui.is_enabled() {
            field.response.request_focus();
            let mut state = field.state;
            state
                .cursor
                .set_char_range(Some(CCursorRange::one(CCursor::new(
                    self.query.chars().count(),
                ))));
            state.store(ui.ctx(), id);
            self.focus = false;
        }
        (field.response.changed(), action)
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        reason = "Scroll positions use egui points and capacity is at least one row"
    )]
    pub fn rows(
        &mut self,
        ui: &mut Ui,
        salt: impl Hash + Debug,
        available: f32,
        height: f32,
        mut row: impl FnMut(&mut Ui, usize, bool) -> bool,
    ) -> Option<usize> {
        let pitch = height + 3.;
        let capacity = ((available + 3.) / pitch).floor().max(1.) as usize;
        if self.page_rows != capacity {
            self.page_rows = capacity;
            self.reveal = true;
        }
        let slots = capacity.min(self.indices.len().max(2));
        let view = slots as f32 * pitch - 3.;
        let mut area = ScrollArea::vertical()
            .id_salt(salt)
            .animated(false)
            .min_scrolled_height(view)
            .max_height(view)
            .auto_shrink([false, false]);
        if self.reveal {
            let first = self
                .position
                .saturating_sub(slots / 2)
                .min(self.indices.len().saturating_sub(slots));
            area = area.vertical_scroll_offset(first as f32 * pitch);
            self.reveal = false;
        }
        let mut selected = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 3.;
            area.show_rows(ui, height, self.indices.len(), |ui, range| {
                for i in range {
                    if row(ui, self.indices[i], self.position == i) {
                        selected = Some(i);
                    }
                }
            });
        });
        if let Some(index) = selected {
            self.position = index;
            self.focus = true;
        }
        selected
    }
}
