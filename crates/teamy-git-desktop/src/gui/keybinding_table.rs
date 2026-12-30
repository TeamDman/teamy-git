use super::keybinding::Hotkeys;
use eframe::egui::Context;
use eframe::egui::Event;
use eframe::egui::Key;
use eframe::egui::Modifiers;
use eframe::egui::PointerButton;
use teamy_git_review::hotkeys::ActionId;
use teamy_git_review::hotkeys::Chord;
use teamy_git_review::hotkeys::HotkeyContext;
use teamy_git_review::hotkeys::HotkeyRegistry;
use teamy_git_review::hotkeys::ReviewAction;

fn chord(key: Key, modifiers: Modifiers) -> Option<Chord> {
    if modifiers.mac_cmd {
        return None;
    }
    Chord::new(
        key.name(),
        modifiers.ctrl || modifiers.command,
        modifiers.alt,
        modifiers.shift,
    )
}

impl Hotkeys {
    /// Windows egui-winit reports a Cut command instead of the Ctrl+Shift+X
    /// key-down. A matching X key-up distinguishes it from Shift+Delete.
    /// Never consume the clipboard event while a text field owns it.
    fn cut_chord(&mut self, ctx: &Context, context: HotkeyContext) -> Option<Chord> {
        let editing = self.editing();
        let blocked =
            !editing && (context == HotkeyContext::Blocked || super::keybinding::typing(ctx));
        if blocked || !ctx.input(|i| i.focused) {
            self.awaiting_x = None;
            return None;
        }
        let scope = (context, editing);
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
                            matched = Chord::new("X", true, false, true);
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
    pub(super) fn take_actions(&mut self, ctx: &Context, context: HotkeyContext) -> Vec<ActionId> {
        let cut = self.cut_chord(ctx, context);
        if self.editing() {
            self.shell_enabled = false;
            ctx.input_mut(|input| {
                input.events.retain(|event| {
                    if matches!(event, Event::Copy | Event::Paste(_) | Event::Cut)
                        && let Some(edit) = &mut self.capture
                    {
                        edit.chord = None;
                        edit.error = Some(
                            "Clipboard shortcut. Choose a different key or release Ctrl+Shift+X."
                                .into(),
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
                            self.capture = None;
                            self.confirm_reset = None;
                        } else if let Some(edit) = &mut self.capture {
                            edit.chord = chord(*key, *modifiers);
                            edit.error = edit
                                .chord
                                .is_none()
                                .then(|| "Unsupported key. Choose a key below.".to_owned());
                        }
                    }
                    !matches!(
                        event,
                        Event::Key { .. }
                            | Event::Text(_)
                            | Event::Paste(_)
                            | Event::Copy
                            | Event::Cut
                            | Event::Ime(_)
                    )
                });
            });
            if let Some(key) = cut
                && let Some(edit) = &mut self.capture
            {
                edit.chord = Some(key);
                edit.error = None;
            }
            return Vec::new();
        }
        let (mut actions, shell) = resolve_events(ctx, &self.current.registry, context);
        if let Some(id) = cut.and_then(|key| self.current.registry.resolve(key, context)) {
            actions.push(id);
        }
        self.shell_enabled = shell;
        actions
    }
}

pub(super) fn resolve_events(
    ctx: &Context,
    registry: &HotkeyRegistry,
    context: HotkeyContext,
) -> (Vec<ActionId>, bool) {
    if context == HotkeyContext::Blocked
        || super::keybinding::typing(ctx)
        || !ctx.input(|i| i.focused)
    {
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
                    key,
                    modifiers,
                    pressed: true,
                    repeat,
                    ..
                } => {
                    let resolved =
                        chord(*key, *modifiers).and_then(|key| registry.resolve(key, context));
                    match resolved {
                        Some(ActionId::Shell(_)) => return !repeat,
                        Some(id) => {
                            if !repeat {
                                actions.push(id);
                            }
                            return false;
                        }
                        None => shell = false,
                    }
                }
                Event::PointerButton {
                    button,
                    pressed: true,
                    ..
                } if review => {
                    let action = match button {
                        PointerButton::Extra1 => ReviewAction::Back,
                        PointerButton::Extra2 => ReviewAction::Forward,
                        _ => return true,
                    };
                    actions.push(ActionId::Reader(action));
                    shell = false;
                    return false;
                }
                _ => {}
            }
            true
        });
    });
    (actions, shell)
}
