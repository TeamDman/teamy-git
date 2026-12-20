use super::ChangedFiles;
use super::ReviewWindowState;
use crate::domain::ExplorerFocus;
use crate::domain::ExplorerRowAction as Action;
use eframe::egui::EventFilter;
use eframe::egui::Key;
use eframe::egui::Modifiers;
use eframe::egui::Sense;
use eframe::egui::Ui;
use eframe::egui::WidgetInfo;
use eframe::egui::WidgetType;
use std::mem;

impl ChangedFiles {
    /// Tab through the list as a single control. The logical row is addressed
    /// by path, independent of which buttons are virtualized this frame.
    pub(super) fn keyboard(
        &mut self,
        ui: &Ui,
        state: &mut ReviewWindowState,
        notice: &mut Option<String>,
    ) {
        self.focused_index = None;
        self.reveal_cursor = false;
        let id = ui.make_persistent_id("explorer-navigation");
        let response = ui.interact(
            ui.available_rect_before_wrap(),
            id,
            Sense::focusable_noninteractive(),
        );
        if !ui.is_enabled() {
            state.cursor.clear();
            return;
        }
        if mem::take(&mut state.cursor.request_focus) && !response.has_focus() {
            response.request_focus();
        }
        if !ui.memory(|memory| memory.has_focus(id)) {
            state.cursor.clear();
            return;
        }
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                id,
                EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                    tab: false,
                },
            );
        });
        let action = ui.input_mut(|input| {
            [
                (Key::ArrowUp, Action::Previous),
                (Key::ArrowDown, Action::Next),
                (Key::ArrowLeft, Action::Left),
                (Key::ArrowRight, Action::Right),
                (Key::PageUp, Action::PageUp),
                (Key::PageDown, Action::PageDown),
                (Key::Home, Action::First),
                (Key::End, Action::Last),
                (Key::Enter, Action::Open),
                (Key::Space, Action::Open),
                (Key::Escape, Action::Clear),
            ]
            .into_iter()
            .find_map(|(key, step)| input.consume_key(Modifiers::NONE, key).then_some(step))
        });
        let tab_in = response.gained_focus() && state.cursor.row.is_none();
        if let Some(step) = action.or(tab_in.then_some(Action::Current)) {
            if let Err(error) =
                state.focus_explorer(ExplorerFocus::Action(step), state.view.view_revision)
            {
                *notice = Some(error.to_string());
            }
            state.cursor.request_focus = false;
        }
        self.focused_index = state
            .cursor
            .row
            .as_ref()
            .and_then(|anchor| state.explorer_index(anchor));
        if self.focused_index.is_none() {
            state.cursor.clear();
            response.surrender_focus();
            return;
        }
        if let Some(anchor) = &state.cursor.row {
            response
                .widget_info(|| WidgetInfo::labeled(WidgetType::Other, true, anchor.path.as_str()));
        }
        if let Some(probe) = &mut self.probe {
            probe.focus(self.focused_index);
        }
        self.reveal_cursor = mem::take(&mut state.cursor.reveal);
    }

    /// Keep the cursor fully visible, moving the fewest rows possible.
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Viewport sizes and row coordinates are measured in points"
    )]
    pub(super) fn cursor_offset(
        &self,
        ui: &Ui,
        state: &mut ReviewWindowState,
        row_height: f32,
        count: usize,
    ) -> Option<f32> {
        let pitch = row_height + ui.spacing().item_spacing.y;
        let height = ui.available_height();
        state.cursor.page = ((height / pitch) as usize).saturating_sub(1).max(1);
        let index = self.focused_index.filter(|_| self.reveal_cursor)?;
        let top = index as f32 * pitch;
        let last = Self::anchored_offset(ui, row_height, count, count);
        // egui rounds the clip and the virtual row independently. Leave
        // half the row gap at the edge so fractional DPI cannot cut the ring.
        let inset = ui.spacing().item_spacing.y * 0.5;
        let min = (top + row_height + inset - height).clamp(0., last);
        let max = (top - inset).clamp(min, last);
        Some(self.scroll_y.clamp(min, max))
    }
}

#[test]
fn filter_down_navigates_without_opening_until_enter() {
    use crate::gui::test_review::markdown_fixture;
    use crate::gui::theme;
    use eframe::egui::Context;
    use eframe::egui::Event;
    use eframe::egui::RawInput;
    let (_dir, mut state) = markdown_fixture("First paragraph.");
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut explorer = ChangedFiles {
        focus: true,
        ..ChangedFiles::default()
    };
    let original = state.view.clone();
    let mut frame = |state: &mut ReviewWindowState, keys: &[Key]| {
        let mut notice = None;
        ctx.run_ui(
            RawInput {
                events: keys
                    .iter()
                    .map(|&key| Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    })
                    .collect(),
                ..RawInput::default()
            },
            |ui| {
                explorer.show(ui, state, &mut notice);
            },
        )
        .textures_delta
        .clear();
        assert_eq!(notice, None);
        state
            .cursor
            .row
            .as_ref()
            .map(|anchor| anchor.path.as_str().to_owned())
    };
    assert_eq!(frame(&mut state, &[]), None);
    assert_eq!(
        frame(&mut state, &[Key::ArrowDown]).as_deref(),
        Some("a.md")
    );
    assert_eq!(
        frame(&mut state, &[Key::ArrowDown]).as_deref(),
        Some("b.md")
    );
    assert_eq!(frame(&mut state, &[]).as_deref(), Some("b.md"));
    assert_eq!(frame(&mut state, &[Key::Home]).as_deref(), Some("a.md"));
    assert_eq!(frame(&mut state, &[Key::End]).as_deref(), Some("b.md"));
    assert_eq!(state.view, original);
    assert_eq!(frame(&mut state, &[Key::Enter]).as_deref(), Some("b.md"));
    assert_eq!(state.view.selected_file.as_ref().unwrap().as_str(), "b.md");
    assert_eq!(state.view.open_tabs.len(), 2);
    assert_eq!(frame(&mut state, &[Key::Escape]), None);
    assert_eq!(frame(&mut state, &[Key::ArrowUp]), None);
    assert_eq!(state.view.view_revision.value(), 2);
}
