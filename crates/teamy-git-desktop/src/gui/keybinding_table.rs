use super::egui_key_input::egui_key_to_stroke;
use super::egui_key_input::egui_modifiers_state;
use super::keybinding::Hotkeys;
use eframe::egui::Context;
use eframe::egui::Event;
use eframe::egui::InputState;
use eframe::egui::Key;
use eframe::egui::PointerButton;
use std::time::Instant;
use teamy_git_review::hotkeys::ActionId;
use teamy_git_review::hotkeys::ChordDispatchOutcome;
use teamy_git_review::hotkeys::ChordDispatcher;
use teamy_git_review::hotkeys::HotkeyContext;
use teamy_git_review::hotkeys::HotkeyRegistry;
use teamy_git_review::hotkeys::KeyModifiersState;
use teamy_git_review::hotkeys::KeySequence;
use teamy_git_review::hotkeys::KeyStroke;
use teamy_git_review::hotkeys::RecorderEscapeAction;
use teamy_git_review::hotkeys::ReviewAction;

fn current_modifiers(input: &InputState) -> KeyModifiersState {
    let mut held = input.modifiers;
    for event in &input.events {
        if let Event::ModifiersChanged(value) = event {
            held = *value;
        }
    }
    egui_modifiers_state(held)
}

fn is_consumed_during_recording(event: &Event) -> bool {
    matches!(
        event,
        Event::Key { .. }
            | Event::Text(_)
            | Event::Paste(_)
            | Event::Copy
            | Event::Cut
            | Event::Ime(_)
    )
}

impl Hotkeys {
    /// Windows egui-winit reports a Cut command instead of the Ctrl+Shift+X
    /// key-down. A matching X key-up distinguishes it from Shift+Delete.
    /// Never consume the clipboard event while a text field owns it.
    fn cut_stroke(&mut self, ctx: &Context, context: HotkeyContext) -> Option<KeyStroke> {
        let capturing = self.shortcuts_suspended();
        let blocked =
            !capturing && (context == HotkeyContext::Blocked || super::keybinding::typing(ctx));
        if blocked || !ctx.input(|i| i.focused) {
            self.awaiting_x = None;
            return None;
        }
        let scope = (context, capturing);
        let mut matched = None;
        ctx.input(|input| {
            let mut held = self.previous_modifiers;
            for event in &input.events {
                match event {
                    Event::ModifiersChanged(value) => held = *value,
                    Event::Cut => {
                        self.awaiting_x = (held.ctrl && held.shift && !held.alt && !held.mac_cmd)
                            .then_some(scope);
                    }
                    Event::Key {
                        key: Key::X,
                        pressed: false,
                        ..
                    } => {
                        if self.awaiting_x.take() == Some(scope) {
                            matched = KeyStroke::new("X", true, false, true);
                        }
                    }
                    Event::Key { .. }
                    | Event::PointerButton { .. }
                    | Event::WindowFocused(false) => {
                        self.awaiting_x = None;
                    }
                    _ => {}
                }
            }
            self.previous_modifiers = input.modifiers;
        });
        matched
    }

    /// Called once at the start of the first layout pass, before the shell or any widget.
    #[cfg(test)]
    pub(super) fn take_actions(&mut self, ctx: &Context, context: HotkeyContext) -> Vec<ActionId> {
        self.take_actions_at(ctx, context, Instant::now())
    }

    pub(super) fn take_actions_at(
        &mut self,
        ctx: &Context,
        context: HotkeyContext,
        now: Instant,
    ) -> Vec<ActionId> {
        let cut = self.cut_stroke(ctx, context);
        if self.editing() {
            self.handle_editor_capture(ctx, cut);
            return Vec::new();
        }
        if self.recording_search() {
            self.handle_search_capture(ctx, cut);
            return Vec::new();
        }
        self.dispatcher.expire_if_needed(now);
        let (mut actions, mut shell) = resolve_events_with_dispatcher(
            ctx,
            &self.current.registry,
            context,
            &mut self.dispatcher,
            now,
        );
        if let Some(stroke) = cut {
            match self.dispatcher.feed(
                stroke,
                now,
                |seq| self.current.registry.resolve(seq, context),
                |prefix| self.current.registry.has_chord_prefix(prefix, context),
            ) {
                ChordDispatchOutcome::Matched(ActionId::Shell(_))
                | ChordDispatchOutcome::Unmatched => {}
                ChordDispatchOutcome::Matched(id) => actions.push(id),
                ChordDispatchOutcome::Pending(_)
                | ChordDispatchOutcome::CancelledMismatch { .. } => shell = false,
            }
        }
        if let Some(wait) = self.dispatcher.remaining_timeout(now) {
            ctx.request_repaint_after(wait);
        }
        self.shell_enabled = shell && !self.dispatcher.is_pending();
        actions
    }

    fn handle_editor_capture(&mut self, ctx: &Context, cut: Option<KeyStroke>) {
        self.shell_enabled = false;
        self.dispatcher.cancel();
        let mut close_capture = false;
        let mut confirm_enter = false;
        ctx.input_mut(|input| {
            let held = current_modifiers(input);
            if let Some(edit) = &mut self.capture {
                edit.recorder.set_held_modifiers(held);
            }
            input.events.retain(|event| {
                if matches!(event, Event::Copy | Event::Paste(_) | Event::Cut)
                    && let Some(edit) = &mut self.capture
                    && edit.recorder.is_recording()
                {
                    edit.recorder.set_error(
                        "Clipboard shortcut. Choose a different key or release Ctrl+Shift+X.",
                    );
                }
                if let Event::Key {
                    key,
                    modifiers,
                    pressed: true,
                    repeat: false,
                    ..
                } = event
                {
                    if *key == Key::Escape {
                        if let Some(edit) = &mut self.capture {
                            if edit.recorder.handle_escape() == RecorderEscapeAction::Cancelled {
                                close_capture = true;
                            }
                        } else {
                            self.confirm_reset = None;
                        }
                    } else if let Some(edit) = &mut self.capture {
                        if !edit.recorder.is_recording()
                            && *key == Key::Enter
                            && modifiers.is_none()
                        {
                            confirm_enter = true;
                        } else if !edit.recorder.is_recording()
                            && *key == Key::Backspace
                            && modifiers.is_none()
                        {
                            edit.recorder.restart();
                        } else if edit.recorder.is_recording() {
                            if let Some(stroke) = egui_key_to_stroke(*key, *modifiers) {
                                edit.recorder.record_stroke(stroke);
                            } else {
                                edit.recorder
                                    .set_error("Unsupported key. Press a supported key combo.");
                            }
                        }
                    }
                }
                !is_consumed_during_recording(event)
            });
        });
        if let Some(stroke) = cut
            && let Some(edit) = &mut self.capture
            && edit.recorder.is_recording()
        {
            edit.recorder.record_stroke(stroke);
        }
        if close_capture {
            self.capture = None;
        } else if confirm_enter && let Some(capture) = self.capture.clone() {
            let revision = self.current.source.revision();
            if capture.revision == revision
                && self.error.is_none()
                && capture.recorder.error().is_none()
                && let Some(recorded) = capture.recorded()
                && recorded.reserved_for_clipboard().is_none()
                && self
                    .current
                    .registry
                    .conflicts_for(capture.action, recorded, capture.original)
                    .is_empty()
                && let Some(edit) = capture.edit()
                && self.apply(ctx, edit, &capture.revision)
            {
                self.selected = Some((capture.action, Some(recorded)));
                self.capture = None;
            }
        }
    }

    fn handle_search_capture(&mut self, ctx: &Context, cut: Option<KeyStroke>) {
        self.shell_enabled = false;
        self.dispatcher.cancel();
        ctx.input_mut(|input| {
            let held = current_modifiers(input);
            self.search_recorder.set_held_modifiers(held);
            input.events.retain(|event| {
                if matches!(event, Event::Copy | Event::Paste(_) | Event::Cut) {
                    self.search_recorder.set_error(
                        "Clipboard shortcut. Press another key or release Ctrl+Shift+X.",
                    );
                }
                if let Event::Key {
                    key,
                    modifiers,
                    pressed: true,
                    repeat: false,
                    ..
                } = event
                {
                    if *key == Key::Escape {
                        self.search_recorder.stop();
                    } else if let Some(stroke) = egui_key_to_stroke(*key, *modifiers) {
                        self.search_recorder.record_stroke(stroke);
                    } else {
                        self.search_recorder.set_error("Unsupported key.");
                    }
                }
                !is_consumed_during_recording(event)
            });
        });
        if let Some(stroke) = cut
            && self.search_recorder.is_recording()
        {
            self.search_recorder.record_stroke(stroke);
        }
    }
}

#[cfg(test)]
pub(super) fn resolve_events(
    ctx: &Context,
    registry: &HotkeyRegistry,
    context: HotkeyContext,
) -> (Vec<ActionId>, bool) {
    resolve_events_with_dispatcher(
        ctx,
        registry,
        context,
        &mut ChordDispatcher::default(),
        Instant::now(),
    )
}

pub(super) fn resolve_events_with_dispatcher(
    ctx: &Context,
    registry: &HotkeyRegistry,
    context: HotkeyContext,
    dispatcher: &mut ChordDispatcher,
    now: Instant,
) -> (Vec<ActionId>, bool) {
    if context == HotkeyContext::Blocked
        || super::keybinding::typing(ctx)
        || !ctx.input(|i| i.focused)
    {
        dispatcher.cancel();
        return (Vec::new(), false);
    }
    let review = matches!(context, HotkeyContext::Review | HotkeyContext::Selection);
    let mut actions = Vec::new();
    let mut shell = true;
    // The shell uses loose modifier matching. Only let it inspect an exact,
    // in-scope shell shortcut. A removed reader key must never fall through.
    ctx.input_mut(|input| {
        input.events.retain(|event| {
            match event {
                Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    repeat: false,
                    ..
                } if dispatcher.is_pending() => {
                    dispatcher.cancel();
                    shell = false;
                    return false;
                }
                Event::Key {
                    key,
                    modifiers,
                    pressed: true,
                    repeat,
                    ..
                } => {
                    if *repeat {
                        if dispatcher.is_pending() {
                            shell = false;
                            return false;
                        }
                        if let Some(stroke) = egui_key_to_stroke(*key, *modifiers)
                            && registry
                                .resolve(KeySequence::single(stroke), context)
                                .is_some()
                        {
                            return false;
                        }
                        shell = false;
                        return true;
                    }
                    if let Some(stroke) = egui_key_to_stroke(*key, *modifiers) {
                        match dispatcher.feed(
                            stroke,
                            now,
                            |sequence| registry.resolve(sequence, context),
                            |prefix| registry.has_chord_prefix(prefix, context),
                        ) {
                            ChordDispatchOutcome::Matched(ActionId::Shell(_)) => return true,
                            ChordDispatchOutcome::Matched(id) => {
                                actions.push(id);
                                return false;
                            }
                            ChordDispatchOutcome::Pending(_)
                            | ChordDispatchOutcome::CancelledMismatch { .. } => {
                                shell = false;
                                return false;
                            }
                            ChordDispatchOutcome::Unmatched => shell = false,
                        }
                    } else if dispatcher.is_pending() {
                        dispatcher.cancel();
                        shell = false;
                        return false;
                    } else {
                        shell = false;
                    }
                }
                Event::PointerButton {
                    button,
                    pressed: true,
                    ..
                } => {
                    dispatcher.cancel();
                    if review {
                        let action = match button {
                            PointerButton::Extra1 => ReviewAction::Back,
                            PointerButton::Extra2 => ReviewAction::Forward,
                            _ => return true,
                        };
                        actions.push(ActionId::Reader(action));
                        shell = false;
                        return false;
                    }
                }
                Event::WindowFocused(false) => {
                    dispatcher.cancel();
                }
                _ => {}
            }
            true
        });
    });
    (actions, shell)
}
