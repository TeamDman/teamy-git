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
use teamy_git_review::hotkeys::DEFAULT_CHORD_TIMEOUT;
use teamy_git_review::hotkeys::HotkeyContext;
use teamy_git_review::hotkeys::HotkeyEdit;
use teamy_git_review::hotkeys::KEY_NAMES;
use teamy_git_review::hotkeys::KeySequence;
use teamy_git_review::hotkeys::KeyStroke;
use teamy_git_review::hotkeys::ReviewAction;
use tempfile::TempDir;
use tempfile::tempdir;

const TOGGLE: ActionId = ActionId::Reader(ReviewAction::ToggleReviewed);
const ADVANCE: ActionId = ActionId::Reader(ReviewAction::MarkReviewedAndAdvance);
const SHOW_LINKS: ActionId = ActionId::Reader(ReviewAction::ShowLinks);

fn seq(text: &str) -> KeySequence {
    text.parse().unwrap()
}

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

fn key_down(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        modifiers,
        pressed: true,
        repeat: false,
        physical_key: None,
    }
}

fn dispatch(ctx: &Context, state: &mut Hotkeys, key: Key, modifiers: Modifiers) -> Vec<ActionId> {
    dispatch_events_at(ctx, state, key_events(key, modifiers), Instant::now())
}

fn dispatch_at(
    ctx: &Context,
    state: &mut Hotkeys,
    key: Key,
    modifiers: Modifiers,
    now: Instant,
) -> Vec<ActionId> {
    dispatch_events_at(ctx, state, key_events(key, modifiers), now)
}

fn dispatch_events(ctx: &Context, state: &mut Hotkeys, events: Vec<Event>) -> Vec<ActionId> {
    dispatch_events_at(ctx, state, events, Instant::now())
}

fn dispatch_events_at(
    ctx: &Context,
    state: &mut Hotkeys,
    events: Vec<Event>,
    now: Instant,
) -> Vec<ActionId> {
    let mut actions = Vec::new();
    let mut output = ctx.run_ui(
        RawInput {
            focused: true,
            events,
            ..RawInput::default()
        },
        |_| {
            if ctx.current_pass_index() == 0 {
                actions = state.take_actions_at(ctx, HotkeyContext::Review, now);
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
            KeyStroke::new(key.name(), false, false, false)
                .unwrap()
                .key(),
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
    state.start_capture(TOGGLE, Some(seq("K")));
    let base = state.capture.as_ref().unwrap().revision.clone();
    write("L");
    tick(&mut state);
    tick(&mut state);
    assert!(!state.apply(&ctx, HotkeyEdit::Set(TOGGLE, seq("Y")), &base));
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
        state
            .capture
            .as_ref()
            .unwrap()
            .recorded()
            .unwrap()
            .to_string(),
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
        state
            .capture
            .as_ref()
            .unwrap()
            .recorded()
            .unwrap()
            .to_string(),
        "Ctrl+B"
    );
    // First Escape clears the recorded sequence while keeping the recorder open.
    assert_eq!(dispatch(&ctx, &mut state, Key::Escape, Modifiers::NONE), []);
    assert!(state.capture.is_some());
    assert_eq!(state.capture.as_ref().unwrap().recorded(), None);
    // Second Escape cancels when empty.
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

fn setup_chord_state(ctx: &Context, dir: &TempDir) -> Hotkeys {
    let mut state = Hotkeys::new(&AppHome(dir.path().to_owned()), ctx);
    let rev = state.current.source.revision();
    assert!(state.apply(ctx, HotkeyEdit::Remove(SHOW_LINKS, None), &rev));
    let rev = state.current.source.revision();
    assert!(state.apply(ctx, HotkeyEdit::Set(TOGGLE, seq("Ctrl+K Ctrl+S")), &rev));
    let rev = state.current.source.revision();
    assert!(state.apply(ctx, HotkeyEdit::Set(ADVANCE, seq("Ctrl+K B")), &rev));
    state
}

#[test]
fn pending_chord_dispatch_handles_prefix_repeat_match_and_mismatch() {
    let dir = tempdir().unwrap();
    let ctx = Context::default();
    let mut state = setup_chord_state(&ctx, &dir);
    let t0 = Instant::now();

    // Hold Ctrl+K down (without releasing yet) to exercise real OS key-repeat in egui.
    assert_eq!(
        dispatch_events_at(
            &ctx,
            &mut state,
            vec![key_down(Key::K, Modifiers::CTRL)],
            t0
        ),
        []
    );
    assert!(state.has_pending_chord());
    assert!(!state.shell_enabled);
    assert_eq!(
        state.chord_status(t0).as_deref(),
        Some("Waiting for second key of chord (Ctrl+K …)")
    );

    // Key-repeat while holding the prefix must not break the pending chord.
    let repeat_k = vec![Event::Key {
        key: Key::K,
        modifiers: Modifiers::CTRL,
        pressed: true,
        repeat: true,
        physical_key: None,
    }];
    assert_eq!(
        dispatch_events_at(&ctx, &mut state, repeat_k, t0 + Duration::from_millis(120)),
        []
    );
    assert!(state.has_pending_chord());

    // Release K, then press Ctrl+S to complete the chord.
    let release_k = vec![Event::Key {
        key: Key::K,
        modifiers: Modifiers::CTRL,
        pressed: false,
        repeat: false,
        physical_key: None,
    }];
    assert_eq!(
        dispatch_events_at(&ctx, &mut state, release_k, t0 + Duration::from_millis(180)),
        []
    );
    assert_eq!(
        dispatch_at(
            &ctx,
            &mut state,
            Key::S,
            Modifiers::CTRL,
            t0 + Duration::from_millis(300)
        ),
        [TOGGLE]
    );
    assert!(!state.has_pending_chord());

    // Second chord sharing Ctrl+K prefix resolves cleanly too.
    let t1 = t0 + Duration::from_secs(1);
    assert_eq!(
        dispatch_at(&ctx, &mut state, Key::K, Modifiers::CTRL, t1),
        []
    );
    assert_eq!(
        dispatch_at(
            &ctx,
            &mut state,
            Key::B,
            Modifiers::NONE,
            t1 + Duration::from_millis(200)
        ),
        [ADVANCE]
    );

    // Mismatched second stroke consumes the stroke without firing an unrelated binding.
    let t2 = t1 + Duration::from_secs(1);
    assert_eq!(
        dispatch_at(&ctx, &mut state, Key::K, Modifiers::CTRL, t2),
        []
    );
    assert_eq!(
        dispatch_at(
            &ctx,
            &mut state,
            Key::W,
            Modifiers::CTRL,
            t2 + Duration::from_millis(200)
        ),
        []
    );
    assert!(!state.has_pending_chord());
}

#[test]
fn pending_chord_dispatch_handles_escape_cancel_and_timeout() {
    let dir = tempdir().unwrap();
    let ctx = Context::default();
    let mut state = setup_chord_state(&ctx, &dir);
    let t0 = Instant::now();

    assert_eq!(
        dispatch_at(&ctx, &mut state, Key::K, Modifiers::CTRL, t0),
        []
    );
    assert!(state.has_pending_chord());
    assert_eq!(
        dispatch_at(
            &ctx,
            &mut state,
            Key::Escape,
            Modifiers::NONE,
            t0 + Duration::from_millis(150)
        ),
        []
    );
    assert!(!state.has_pending_chord());

    let t1 = t0 + Duration::from_secs(1);
    assert_eq!(
        dispatch_at(&ctx, &mut state, Key::K, Modifiers::CTRL, t1),
        []
    );
    assert!(state.has_pending_chord());
    let after_timeout = t1 + DEFAULT_CHORD_TIMEOUT + Duration::from_millis(50);
    // After timeout, pressing Ctrl+S executes normal SaveDraft instead of the expired chord.
    assert_eq!(
        dispatch_at(&ctx, &mut state, Key::S, Modifiers::CTRL, after_timeout),
        [ActionId::Reader(ReviewAction::SaveDraft)]
    );
    assert!(!state.has_pending_chord());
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
            if ctx.current_pass_index() == 0 {
                let _ = state.take_actions(ctx, HotkeyContext::Other);
            }
            if state.editing() {
                ui.disable();
            }
            hotkeys_view::show(ui, state);
            if state.editing() {
                hotkeys_view::editor(ctx, state);
            }
        },
    );
    output.textures_delta.clear();
    output
}

fn visible_texts(output: &FullOutput) -> Vec<String> {
    output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

fn visible_actions(output: &FullOutput) -> Vec<ActionId> {
    let mut names = Vec::new();
    for shape in &output.shapes {
        if let Shape::Text(text) = &shape.shape
            && let Some(action) = ACTIONS
                .iter()
                .find(|entry| entry.id.display().1 == text.galley.text())
        {
            names.push((text.visual_bounding_rect().center().y, action.id));
        }
    }
    names.sort_by(|a, b| a.0.total_cmp(&b.0));
    names.into_iter().map(|(_, id)| id).collect()
}

fn click(ctx: &Context, state: &mut Hotkeys, label: &str) {
    let output = frame(ctx, state, vec![]);
    let pos = output
        .shapes
        .iter()
        .rev()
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
                visible_texts(&output)
                    .into_iter()
                    .take(25)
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
fn reflected_headers_sort_and_live_recorder_saves_single_and_chord_bindings() {
    let dir = tempdir().unwrap();
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut state = Hotkeys::new(&AppHome(dir.path().to_owned()), &ctx);
    let order = |state: &mut Hotkeys| visible_actions(&frame(&ctx, state, vec![]));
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

    // Open live recorder with Add…: modifier-only preview does not commit a stroke.
    click(&ctx, &mut state, "Add…");
    assert!(state.editing());
    let preview = frame(
        &ctx,
        &mut state,
        vec![Event::ModifiersChanged(Modifiers::CTRL | Modifiers::SHIFT)],
    );
    assert!(
        visible_texts(&preview)
            .iter()
            .any(|text| text == "Ctrl+Shift+…")
    );
    assert_eq!(state.capture.as_ref().unwrap().recorded(), None);

    // Record a single stroke (Alt+A) and save directly.
    let _ = frame(&ctx, &mut state, key_events(Key::A, Modifiers::ALT));
    assert_eq!(
        state.capture.as_ref().unwrap().recorded(),
        Some(seq("Alt+A"))
    );
    click(&ctx, &mut state, "Save");
    assert!(!state.editing());
    assert_eq!(
        state.store.load().unwrap().registry.keys(action),
        &[key, seq("Alt+A")]
    );

    // Change the newly added binding to a two-stroke chord (G G) via live recording.
    click(&ctx, &mut state, "Change…");
    assert!(state.editing());
    let _ = frame(&ctx, &mut state, key_events(Key::G, Modifiers::NONE));
    let _ = frame(&ctx, &mut state, key_events(Key::G, Modifiers::NONE));
    assert_eq!(state.capture.as_ref().unwrap().recorded(), Some(seq("G G")));
    assert!(!state.capture.as_ref().unwrap().recorder.is_recording());
    click(&ctx, &mut state, "Record again");
    assert!(state.capture.as_ref().unwrap().recorder.is_recording());
    assert_eq!(state.capture.as_ref().unwrap().recorded(), None);

    // Re-record G G and save.
    let _ = frame(&ctx, &mut state, key_events(Key::G, Modifiers::NONE));
    let _ = frame(&ctx, &mut state, key_events(Key::G, Modifiers::NONE));
    click(&ctx, &mut state, "Save");
    assert_eq!(
        state.store.load().unwrap().registry.keys(action),
        &[key, seq("G G")]
    );

    // Enter on a selected editable row opens the live recorder immediately.
    let _ = frame(
        &ctx,
        &mut state,
        vec![key_down(Key::Enter, Modifiers::NONE)],
    );
    assert!(state.editing());
    click(&ctx, &mut state, "Cancel");
    assert!(!state.editing());

    click(&ctx, &mut state, "Reset all…");
    click(&ctx, &mut state, "Restore defaults");
    assert_eq!(state.store.load().unwrap().registry.keys(action), &[key]);
}

#[test]
fn live_recorder_shows_inline_exact_and_prefix_conflicts_and_blocks_save() {
    let dir = tempdir().unwrap();
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut state = Hotkeys::new(&AppHome(dir.path().to_owned()), &ctx);

    // Record Ctrl+K Ctrl+S on review.toggleReviewed while review.showLinks owns Ctrl+K in Review.
    state.start_capture(TOGGLE, Some(seq("V")));
    let _ = frame(&ctx, &mut state, key_events(Key::K, Modifiers::CTRL));
    let out = frame(&ctx, &mut state, key_events(Key::S, Modifiers::CTRL));
    let texts = visible_texts(&out);
    assert!(
        texts.iter().any(|text| {
            text.contains("Chord prefix conflict")
                && text.contains("review.showLinks")
                && text.contains("In review")
        }),
        "Expected inline chord prefix conflict warning, got: {texts:?}"
    );
    // Pressing Enter while conflicted must NOT save.
    let _ = frame(
        &ctx,
        &mut state,
        vec![key_down(Key::Enter, Modifiers::NONE)],
    );
    assert!(state.editing());
    assert_eq!(
        state.store.load().unwrap().registry.keys(TOGGLE),
        &[seq("V")]
    );

    // Clear and record an exact duplicate (Shift+V owned by review.markReviewedAndAdvance).
    click(&ctx, &mut state, "Clear");
    let out = frame(&ctx, &mut state, key_events(Key::V, Modifiers::SHIFT));
    let texts = visible_texts(&out);
    assert!(
        texts.iter().any(|text| {
            text.contains("Exact duplicate")
                && text.contains("review.markReviewedAndAdvance")
                && text.contains("In review")
        }),
        "Expected inline exact duplicate warning, got: {texts:?}"
    );

    // Escape clears first, then closes on the second Escape without writing changes.
    let _ = frame(&ctx, &mut state, key_events(Key::Escape, Modifiers::NONE));
    assert!(state.editing());
    assert_eq!(state.capture.as_ref().unwrap().recorded(), None);
    let _ = frame(&ctx, &mut state, key_events(Key::Escape, Modifiers::NONE));
    assert!(!state.editing());
    assert_eq!(
        state.store.load().unwrap().registry.keys(TOGGLE),
        &[seq("V")]
    );
}

#[test]
fn record_to_search_filters_single_strokes_and_chords_and_pauses_shortcuts() {
    let dir = tempdir().unwrap();
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut state = Hotkeys::new(&AppHome(dir.path().to_owned()), &ctx);

    // Bind Shift+B to an action and Ctrl+K Ctrl+S to another action so both exist to filter.
    let rev = state.current.source.revision();
    assert!(state.apply(&ctx, HotkeyEdit::Remove(SHOW_LINKS, None), &rev));
    let rev = state.current.source.revision();
    assert!(state.apply(
        &ctx,
        HotkeyEdit::Set(ActionId::Reader(ReviewAction::CopyFullPath), seq("Shift+B")),
        &rev
    ));
    let rev = state.current.source.revision();
    assert!(state.apply(&ctx, HotkeyEdit::Set(TOGGLE, seq("Ctrl+K Ctrl+S")), &rev));

    // Toggle Record keys on.
    click(&ctx, &mut state, "Record keys");
    assert!(state.recording_search());

    // Pressing Shift+B filters ONLY to bindings starting with Shift+B (not Ctrl+Shift+B!)
    // and suspends normal app/shell shortcuts.
    let _ = frame(&ctx, &mut state, key_events(Key::B, Modifiers::SHIFT));
    assert!(!state.shell_enabled);
    let out = frame(&ctx, &mut state, vec![]);
    let shown = visible_actions(&out);
    assert_eq!(shown, vec![ActionId::Reader(ReviewAction::CopyFullPath)]);

    // Clear and record a two-stroke chord Ctrl+K Ctrl+S.
    click(&ctx, &mut state, "Clear");
    assert!(state.recording_search());
    let _ = frame(&ctx, &mut state, key_events(Key::K, Modifiers::CTRL));
    let _ = frame(&ctx, &mut state, key_events(Key::S, Modifiers::CTRL));
    let out = frame(&ctx, &mut state, vec![]);
    let shown = visible_actions(&out);
    assert_eq!(shown, vec![TOGGLE]);

    // Escape exits Record keys mode cleanly while retaining the filtered result.
    let _ = frame(&ctx, &mut state, key_events(Key::Escape, Modifiers::NONE));
    assert!(!state.recording_search());
    let out = frame(&ctx, &mut state, vec![]);
    assert_eq!(visible_actions(&out), vec![TOGGLE]);

    // Clicking Clear removes the recorded filter and shows all rows again.
    click(&ctx, &mut state, "Clear");
    let out = frame(&ctx, &mut state, vec![]);
    assert!(visible_actions(&out).len() > 5);

    // Recording F7 matches only bindings starting with F7, not Shift+F7 or unrelated rows.
    click(&ctx, &mut state, "Record keys");
    let _ = frame(&ctx, &mut state, key_events(Key::F7, Modifiers::NONE));
    let out = frame(&ctx, &mut state, vec![]);
    assert_eq!(
        visible_actions(&out),
        vec![ActionId::Reader(ReviewAction::NextChange)]
    );
}

#[test]
fn live_recorder_captures_super_modifier_and_suspends_app_hotkeys() {
    let dir = tempdir().unwrap();
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut state = Hotkeys::new(&AppHome(dir.path().to_owned()), &ctx);

    state.start_capture(TOGGLE, Some(seq("V")));
    // Pressing Ctrl+W while recording records Ctrl+W instead of firing review.closeTab.
    assert_eq!(dispatch(&ctx, &mut state, Key::W, Modifiers::CTRL), []);
    assert!(!state.shell_enabled);
    assert_eq!(
        state.capture.as_ref().unwrap().recorded(),
        Some(seq("Ctrl+W"))
    );

    // Clear via Escape, then record Super+P.
    let _ = dispatch(&ctx, &mut state, Key::Escape, Modifiers::NONE);
    assert_eq!(state.capture.as_ref().unwrap().recorded(), None);
    let _ = dispatch(
        &ctx,
        &mut state,
        Key::P,
        Modifiers::MAC_CMD | Modifiers::COMMAND,
    );
    assert_eq!(
        state.capture.as_ref().unwrap().recorded(),
        Some(seq("Super+P"))
    );
}
