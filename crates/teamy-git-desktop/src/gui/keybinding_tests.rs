use super::hotkeys_view;
use super::keybinding::Hotkeys;
use super::theme;
use crate::paths::AppHome;
use crate::store::AtomicFileWriter;
use eframe::egui::Context;
use eframe::egui::Event;
use eframe::egui::FullOutput;
use eframe::egui::Key;
use eframe::egui::Modifiers;
use eframe::egui::PointerButton;
use eframe::egui::Pos2;
use eframe::egui::RawInput;
use eframe::egui::Rect;
use eframe::egui::Shape;
use eframe::egui::TextEdit;
use eframe::egui::vec2;
use std::collections::HashSet;
use std::time::Duration;
use std::time::Instant;
use teamy_git_review::hotkeys::ACTIONS;
use teamy_git_review::hotkeys::ActionId;
use teamy_git_review::hotkeys::Chord;
use teamy_git_review::hotkeys::HotkeyContext;
use teamy_git_review::hotkeys::HotkeyEdit;
use teamy_git_review::hotkeys::KEY_NAMES;
use teamy_git_review::hotkeys::ReviewAction;
use tempfile::tempdir;

const TOGGLE: ActionId = ActionId::Reader(ReviewAction::ToggleReviewed);
const ADVANCE: ActionId = ActionId::Reader(ReviewAction::MarkReviewedAndAdvance);

fn key_events(key: Key, modifiers: Modifiers) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key,
            modifiers,
            pressed,
            repeat: false,
            physical_key: None,
        })
        .into()
}

fn dispatch(ctx: &Context, state: &mut Hotkeys, key: Key, modifiers: Modifiers) -> Vec<ActionId> {
    dispatch_events(ctx, state, key_events(key, modifiers))
}

fn dispatch_events(ctx: &Context, state: &mut Hotkeys, events: Vec<Event>) -> Vec<ActionId> {
    let mut actions = Vec::new();
    let mut output = ctx.run_ui(
        RawInput {
            focused: true,
            events,
            ..RawInput::default()
        },
        |_| {
            if ctx.current_pass_index() == 0 {
                actions = state.take_actions(ctx, HotkeyContext::Review);
            }
        },
    );
    output.textures_delta.clear();
    actions
}

#[test]
fn catalog_uses_supported_logical_keys_and_stable_ids() {
    for name in KEY_NAMES {
        let key = Key::from_name(name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(
            Chord::new(key.name(), false, false, false).unwrap().key(),
            *name
        );
    }
    let mut ids = HashSet::new();
    for action in ACTIONS {
        assert!(ids.insert(action.name));
    }
}

#[test]
fn dispatch_reloads_atomic_replacements_and_recovers_without_overwriting_external_edits() {
    let dir = tempdir().unwrap();
    let ctx = Context::default();
    let mut state = Hotkeys::new(&AppHome(dir.path().to_owned()), &ctx);
    let path = state.store.path.clone();
    let mut now = Instant::now();
    let mut tick = |state: &mut Hotkeys| {
        now += Duration::from_secs(1);
        state.poll(&ctx, now);
    };
    assert_eq!(
        dispatch(&ctx, &mut state, Key::V, Modifiers::NONE),
        [TOGGLE]
    );
    assert_eq!(
        dispatch(&ctx, &mut state, Key::V, Modifiers::SHIFT),
        [ADVANCE]
    );
    let write = |key| {
        let json = format!(
            r#"{{"schema_version":1,"overrides":[{{"action":"review.toggleReviewed","keys":["{key}"]}}]}}"#
        );
        AtomicFileWriter::replace_atomically(&path, json.as_bytes()).unwrap();
    };
    write("J");
    tick(&mut state);
    assert_eq!(
        dispatch(&ctx, &mut state, Key::V, Modifiers::NONE),
        [TOGGLE]
    );
    tick(&mut state);
    assert_eq!(dispatch(&ctx, &mut state, Key::V, Modifiers::NONE), []);
    assert_eq!(
        dispatch(&ctx, &mut state, Key::J, Modifiers::NONE),
        [TOGGLE]
    );
    AtomicFileWriter::replace_atomically(&path, b"{").unwrap();
    tick(&mut state);
    tick(&mut state);
    assert!(state.error.is_some());
    assert_eq!(
        dispatch(&ctx, &mut state, Key::J, Modifiers::NONE),
        [TOGGLE]
    );
    write("K");
    tick(&mut state);
    tick(&mut state);
    assert!(state.error.is_none());
    assert_eq!(
        dispatch(&ctx, &mut state, Key::K, Modifiers::NONE),
        [TOGGLE]
    );
    state.start_capture(TOGGLE, Some("K".parse().unwrap()));
    let base = state.capture.as_ref().unwrap().revision.clone();
    write("L");
    tick(&mut state);
    tick(&mut state);
    assert!(!state.apply(&ctx, HotkeyEdit::Set(TOGGLE, "Y".parse().unwrap()), &base));
    assert_eq!(state.store.load().unwrap().registry.shortcut(TOGGLE), "L");
    state.capture = None;
    assert_eq!(
        dispatch(&ctx, &mut state, Key::L, Modifiers::NONE),
        [TOGGLE]
    );
    state
        .store
        .apply(HotkeyEdit::Remove(TOGGLE, None), None)
        .unwrap();
    state.refresh(&ctx);
    assert_eq!(dispatch(&ctx, &mut state, Key::L, Modifiers::NONE), []);
}

#[test]
fn export_recovers_only_a_paired_cut_and_x_release_and_respects_removal() {
    let dir = tempdir().unwrap();
    let ctx = Context::default();
    let mut state = Hotkeys::new(&AppHome(dir.path().to_owned()), &ctx);
    let export = ActionId::Reader(ReviewAction::ExportDrafts);
    let ctrl_shift = Modifiers::CTRL | Modifiers::COMMAND | Modifiers::SHIFT;
    let cut = || vec![Event::ModifiersChanged(ctrl_shift), Event::Cut];
    let release = |key| vec![key_events(key, ctrl_shift).pop().unwrap()];
    assert_eq!(dispatch_events(&ctx, &mut state, cut()), []);
    assert_eq!(dispatch_events(&ctx, &mut state, release(Key::Delete)), []);
    assert_eq!(dispatch_events(&ctx, &mut state, release(Key::X)), []);
    assert_eq!(dispatch_events(&ctx, &mut state, cut()), []);
    assert_eq!(dispatch_events(&ctx, &mut state, release(Key::X)), [export]);
    assert!(state.apply(&ctx, HotkeyEdit::Remove(export, None), "missing"));
    assert_eq!(dispatch_events(&ctx, &mut state, cut()), []);
    assert_eq!(dispatch_events(&ctx, &mut state, release(Key::X)), []);
    state.start_capture(TOGGLE, None);
    assert_eq!(dispatch_events(&ctx, &mut state, cut()), []);
    assert_eq!(dispatch_events(&ctx, &mut state, release(Key::X)), []);
    assert_eq!(
        state.capture.as_ref().unwrap().chord.unwrap().to_string(),
        "Ctrl+Shift+X"
    );
}

#[test]
fn capture_and_text_focus_suspend_reader_and_shell_commands() {
    let dir = tempdir().unwrap();
    let ctx = Context::default();
    let mut state = Hotkeys::new(&AppHome(dir.path().to_owned()), &ctx);
    state.start_capture(TOGGLE, None);
    assert_eq!(dispatch(&ctx, &mut state, Key::B, Modifiers::CTRL), []);
    assert!(!state.shell_enabled);
    assert_eq!(
        state.capture.as_ref().unwrap().chord.unwrap().to_string(),
        "Ctrl+B"
    );
    assert_eq!(dispatch(&ctx, &mut state, Key::Escape, Modifiers::NONE), []);
    assert!(state.capture.is_none());
    let mut output = ctx.run_ui(RawInput::default(), |ui| {
        ui.add(TextEdit::singleline(&mut String::new()))
            .request_focus();
    });
    output.textures_delta.clear();
    assert!(ctx.text_edit_focused());
    assert_eq!(dispatch(&ctx, &mut state, Key::V, Modifiers::SHIFT), []);
    assert!(!state.shell_enabled);
}

#[test]
fn disabled_review_chord_does_not_leak_to_the_portal_shell() {
    let dir = tempdir().unwrap();
    let ctx = Context::default();
    let mut state = Hotkeys::new(&AppHome(dir.path().to_owned()), &ctx);
    let remove = HotkeyEdit::Remove(ActionId::Reader(ReviewAction::FindSymbol), None);
    assert!(state.apply(&ctx, remove, "missing"));
    assert_eq!(dispatch(&ctx, &mut state, Key::T, Modifiers::CTRL), []);
    assert!(!state.shell_enabled);
    assert_eq!(
        dispatch(&ctx, &mut state, Key::T, Modifiers::CTRL | Modifiers::SHIFT),
        []
    );
    assert!(state.shell_enabled);
}

fn frame(ctx: &Context, state: &mut Hotkeys, events: Vec<Event>) -> FullOutput {
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500., 860.))),
            focused: true,
            events,
            ..RawInput::default()
        },
        |ui| {
            hotkeys_view::show(ui, state);
            if state.editing() {
                hotkeys_view::editor(ctx, state);
            }
        },
    );
    output.textures_delta.clear();
    output
}

fn click(ctx: &Context, state: &mut Hotkeys, label: &str) {
    let output = frame(ctx, state, vec![]);
    let pos = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(t)
                if t.galley.text() == label
                    || t.galley
                        .text()
                        .strip_prefix(label)
                        .is_some_and(|suffix| matches!(suffix, " ↑" | " ↓" | " ↕")) =>
            {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .unwrap_or_else(|| {
            panic!(
                "Missing control {label}. Visible text: {:?}",
                output
                    .shapes
                    .iter()
                    .filter_map(|s| if let Shape::Text(t) = &s.shape {
                        Some(t.galley.text())
                    } else {
                        None
                    })
                    .take(20)
                    .collect::<Vec<_>>()
            )
        });
    for pressed in [true, false] {
        let _ = frame(
            ctx,
            state,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
}

#[test]
fn reflected_headers_sort_and_activation_retains_the_action_and_key() {
    let dir = tempdir().unwrap();
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut state = Hotkeys::new(&AppHome(dir.path().to_owned()), &ctx);
    let order = |state: &mut Hotkeys| {
        let out = frame(&ctx, state, vec![]);
        let mut names = Vec::new();
        for shape in &out.shapes {
            if let Shape::Text(t) = &shape.shape
                && let Some(action) = ACTIONS.iter().find(|a| a.id.display().1 == t.galley.text())
            {
                names.push((t.visual_bounding_rect().center().y, action.id));
            }
        }
        names.sort_by(|a, b| a.0.total_cmp(&b.0));
        names.into_iter().map(|(_, id)| id).collect::<Vec<_>>()
    };
    let original = order(&mut state);
    assert!(original.len() > 3);
    for header in ["Shortcut", "Category", "When", "Origin", "Action"] {
        click(&ctx, &mut state, header);
        let sorted = order(&mut state);
        click(&ctx, &mut state, header);
        assert_ne!(sorted, order(&mut state), "{header}");
    }
    let action = order(&mut state)
        .into_iter()
        .find(|&id| id.editable() && state.current.registry.keys(id).len() == 1)
        .unwrap();
    let key = state.current.registry.keys(action)[0];
    click(&ctx, &mut state, action.display().1);
    assert_eq!(state.selected, Some((action, Some(key))));
    click(&ctx, &mut state, "Remove");
    assert_eq!(state.store.load().unwrap().registry.keys(action), []);
    click(&ctx, &mut state, "Reset");
    assert_eq!(state.store.load().unwrap().registry.keys(action), &[key]);
    click(&ctx, &mut state, "Add…");
    click(&ctx, &mut state, "Choose key");
    click(&ctx, &mut state, "A");
    click(&ctx, &mut state, "Alt");
    click(&ctx, &mut state, "Save");
    assert_eq!(
        state.store.load().unwrap().registry.keys(action),
        &[key, "Alt+A".parse().unwrap()]
    );
    click(&ctx, &mut state, "Change…");
    click(&ctx, &mut state, "Shift");
    click(&ctx, &mut state, "Save");
    assert_eq!(
        state.store.load().unwrap().registry.keys(action),
        &[key, "Alt+Shift+A".parse().unwrap()]
    );
    click(&ctx, &mut state, "Reset all…");
    click(&ctx, &mut state, "Restore defaults");
    assert_eq!(state.store.load().unwrap().registry.keys(action), &[key]);
}
