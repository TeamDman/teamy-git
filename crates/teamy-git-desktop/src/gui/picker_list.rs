use super::PickerRow;
use super::theme;
use eframe::egui::EventFilter;
use eframe::egui::FocusDirection;
use eframe::egui::Key;
use eframe::egui::Modifiers;
use eframe::egui::ScrollArea;
use eframe::egui::TextEdit;
use eframe::egui::Ui;

/// A fixed-height result list. Scroll and render just the rows in the viewport.
#[derive(Debug, Default)]
pub(super) struct PickerList {
    pub selected: usize,
    reveal: bool,
}

impl PickerList {
    /// Up and down navigate the results. Keep the query focused and leave
    /// its caret alone, including on the first frame and with zero matches.
    pub fn query_field<'t>(ui: &Ui, text: &'t mut String) -> TextEdit<'t> {
        if ui.input(|i| {
            !i.modifiers.any() && (i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowUp))
        }) {
            // egui schedules directional focus at the start of the frame.
            ui.memory_mut(|memory| memory.move_focus(FocusDirection::None));
        }
        TextEdit::singleline(text).event_filter(EventFilter {
            horizontal_arrows: true,
            ..EventFilter::default()
        })
    }

    pub fn page(offset: usize, limit: usize, count: usize, forward: bool) -> Option<usize> {
        if forward {
            let next = offset.checked_add(limit)?;
            (next < count).then_some(next)
        } else if offset > 0 {
            let last = count.saturating_sub(1) / limit * limit;
            Some(offset.saturating_sub(limit).min(last))
        } else {
            None
        }
    }

    const ROW_SPACE: f32 = 3.;
    pub const fn at(selected: usize) -> Self {
        Self {
            selected,
            reveal: true,
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        len: usize,
        available_height: f32,
        keyboard: bool,
        row: impl FnMut(&mut Ui, usize, bool) -> bool,
    ) -> Option<usize> {
        self.show_with_height(ui, len, available_height, PickerRow::HEIGHT, keyboard, row)
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Scroll distances are measured in points"
    )]
    pub fn show_with_height(
        &mut self,
        ui: &mut Ui,
        len: usize,
        available_height: f32,
        row_height: f32,
        keyboard: bool,
        mut row: impl FnMut(&mut Ui, usize, bool) -> bool,
    ) -> Option<usize> {
        if len == 0 {
            return None;
        }
        self.selected = self.selected.min(len - 1);
        let mut chosen = None;
        if keyboard {
            for (key, step) in [(Key::ArrowDown, 1), (Key::ArrowUp, len - 1)] {
                if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                    self.selected = (self.selected + step) % len;
                    self.reveal = true;
                }
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
                chosen = Some(self.selected);
            }
        }
        let step = row_height + Self::ROW_SPACE;
        let rows = (available_height.min(456.) / step).floor().max(1.);
        let height = rows.min(len as f32) * step - Self::ROW_SPACE;
        // On the first frame after a prompt expands, the parent area still
        // has its previous size. Reserve exactly the rows that should fit.
        if self.reveal && ui.available_height() < height {
            ui.ctx()
                .request_discard("center the expanded results before capture");
        }
        ui.spacing_mut().item_spacing.y = Self::ROW_SPACE;
        let mut scroll = ScrollArea::vertical()
            .id_salt("matches")
            .animated(false)
            .min_scrolled_height(height)
            .max_height(height)
            .auto_shrink([false, true]);
        if self.reveal {
            scroll = scroll.vertical_scroll_offset(
                ((self.selected as f32 - (rows / 2.).floor()) * step).max(0.),
            );
            self.reveal = false;
        }
        scroll.show_rows(ui, row_height, len, |ui, visible| {
            for i in visible {
                if row(ui, i, self.selected == i) {
                    chosen = Some(i);
                }
            }
        });
        ui.add_space(5.);
        ui.label(theme::secondary("↑ ↓ to choose     Enter to open     Esc to return").size(13.));
        chosen
    }
}
