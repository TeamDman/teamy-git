use super::*;
use crate::paths::AppHome;
use crate::store::AtomicFileWriter;
use std::collections::BTreeSet;
use std::fs;
use std::time::Duration;
use std::time::Instant;
use tempfile::tempdir;

fn seq(text: &str) -> KeySequence {
    text.parse().unwrap()
}

fn stroke(text: &str) -> KeyStroke {
    text.parse().unwrap()
}

const TOGGLE: ActionId = ActionId::Reader(ReviewAction::ToggleReviewed);
const ADVANCE: ActionId = ActionId::Reader(ReviewAction::MarkReviewedAndAdvance);
const SHOW_LINKS: ActionId = ActionId::Reader(ReviewAction::ShowLinks);

#[test]
fn catalog_round_trips_and_scopes_do_not_shadow() {
    let registry = HotkeyRegistry::default();
    let mut ids = BTreeSet::new();
    for spec in ACTIONS {
        assert!(ids.insert(spec.name));
        assert_eq!(spec.name.parse::<ActionId>().unwrap(), spec.id);
        assert_eq!(spec.id.name(), spec.name);
        assert_eq!(spec.id.scope(), spec.scope);
        assert_ne!(spec.id.display().1, "");
        for &name in spec.defaults {
            let sequence = seq(name);
            assert_eq!(sequence.to_string(), name);
            assert_eq!(registry.resolve(sequence, HotkeyContext::Blocked), None);
        }
    }
    assert_eq!(
        registry.resolve(seq("V"), HotkeyContext::Review),
        Some(TOGGLE)
    );
    assert_eq!(
        registry.resolve(seq("Shift+V"), HotkeyContext::Review),
        Some(ADVANCE)
    );
    assert_eq!(
        registry.resolve(seq("Ctrl+T"), HotkeyContext::Review),
        Some(ActionId::Reader(ReviewAction::FindSymbol))
    );
    assert_eq!(
        registry.resolve(seq("Ctrl+T"), HotkeyContext::Launcher),
        Some(ActionId::Shell(ShellAction::NewTab))
    );
    assert_eq!(
        registry.resolve(seq("Ctrl+Enter"), HotkeyContext::Selection),
        Some(ActionId::Comment)
    );
    assert_eq!(
        registry.resolve(seq("Ctrl+Enter"), HotkeyContext::Form),
        Some(ActionId::Submit)
    );
    assert_eq!(
        registry.resolve(seq("Ctrl+Enter"), HotkeyContext::Review),
        None
    );
    for context in [
        HotkeyContext::Other,
        HotkeyContext::Launcher,
        HotkeyContext::Review,
        HotkeyContext::Selection,
    ] {
        assert_eq!(
            registry.resolve(seq("F10"), context),
            Some(ActionId::Shell(ShellAction::ToggleNavigationBars))
        );
        assert_eq!(
            registry.resolve(seq("Ctrl+W"), context),
            Some(ActionId::Shell(ShellAction::CloseTab))
        );
        assert_eq!(
            registry.resolve(seq("Ctrl+Tab"), context),
            Some(ActionId::Shell(ShellAction::NextTab))
        );
        assert_eq!(
            registry.resolve(seq("Ctrl+Shift+Tab"), context),
            Some(ActionId::Shell(ShellAction::PreviousTab))
        );
        assert_eq!(
            registry.resolve(seq("Alt+Left"), context),
            Some(ActionId::Shell(ShellAction::Back))
        );
        assert_eq!(
            registry.resolve(seq("Alt+Right"), context),
            Some(ActionId::Shell(ShellAction::Forward))
        );
    }
}

#[test]
fn canonical_keys_chords_and_strict_schema() {
    assert_eq!(
        seq(" Shift + Control + alt + j ").to_string(),
        "Ctrl+Alt+Shift+J"
    );
    assert_eq!(seq("Meta+X").to_string(), "Super+X");
    assert_eq!(seq("win+shift+b").to_string(), "Shift+Super+B");
    assert_eq!(seq("backtick"), seq("`"));

    // Multi-stroke VS Code chords parse, normalize, and round-trip cleanly.
    let chord = seq("ctrl+k ctrl+s");
    assert!(chord.is_chord());
    assert_eq!(chord.len(), 2);
    assert_eq!(chord.first(), stroke("Ctrl+K"));
    assert_eq!(chord.second(), Some(stroke("Ctrl+S")));
    assert_eq!(chord.to_string(), "Ctrl+K Ctrl+S");
    assert_eq!(seq("Ctrl + K   Ctrl + S"), chord);
    assert_eq!(seq("g g").to_string(), "G G");
    assert_eq!(seq("ctrl+k b").to_string(), "Ctrl+K B");
    assert!(chord.starts_with(seq("Ctrl+K")));
    assert!(chord.starts_with(chord));
    assert!(!chord.starts_with(seq("Ctrl+S")));
    assert!(!seq("Ctrl+K").starts_with(chord));

    for text in [
        "Ctrl+V",
        "Ctrl+C",
        "Ctrl+X",
        "Shift+Delete",
        "Ctrl+Insert",
        "Ctrl+Shift+V",
        "G Ctrl+C",
        "Ctrl+X G",
    ] {
        assert!(
            HotkeyRegistry::default()
                .edited(HotkeyEdit::Set(TOGGLE, seq(text)))
                .unwrap_err()
                .to_string()
                .contains("system clipboard"),
            "{text}"
        );
    }
    for bad in [
        "Escape",
        "Ctrl",
        "A+B",
        "Ctrl+Ctrl+F",
        "Alt++F",
        "Hyper+X",
        "Ctrl+K Ctrl+S Ctrl+D",
        "Ctrl+K Escape",
        "Ctrl+K +",
        "",
        "   ",
        "F25",
    ] {
        assert!(bad.parse::<KeySequence>().is_err(), "{bad}");
    }
    // Single-stroke KeyStroke rejects multi-stroke strings.
    let _ = "Ctrl+K Ctrl+J".parse::<KeyStroke>().unwrap_err();

    for invalid in [
        r#"{"schema_version":2,"overrides":[]}"#,
        r#"{"schema_version":1,"overrides":[],"typo":true}"#,
        r#"{"schema_version":1,"overrides":[{"action":"unknown.id","keys":[]}]}"#,
        r#"{"schema_version":1,"overrides":[{"action":"shell.newTab","keys":[]}]}"#,
        r#"{"schema_version":1,"overrides":[{"action":"review.toggleReviewed","key":"J"}]}"#,
        r#"{"schema_version":1,"overrides":[{"action":"review.toggleReviewed","keys":["J","j"]}]}"#,
        r#"{"schema_version":1,"overrides":[{"action":"review.toggleReviewed","keys":["G","G G"]}]}"#,
        r#"{"schema_version":1,"overrides":[{"action":"review.toggleReviewed","keys":["G G","G"]}]}"#,
        r#"{"schema_version":1,"overrides":[{"action":"review.toggleReviewed","keys":[]},{"action":"review.toggleReviewed","keys":[]}]}"#,
    ] {
        assert!(
            facet_json::from_str::<HotkeyFile>(invalid).is_err()
                || HotkeyRegistry::from_file(facet_json::from_str(invalid).unwrap()).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn chord_prefix_and_exact_conflict_detection() {
    let registry = HotkeyRegistry::default();
    // Default catalog binds Ctrl+K to review.showLinks in Review scope.
    let shadow_conflicts = registry.conflicts_for(TOGGLE, seq("Ctrl+K Ctrl+S"), None);
    assert_eq!(shadow_conflicts.len(), 1);
    assert_eq!(
        shadow_conflicts[0].kind,
        KeySequenceConflictKind::PrefixShadow
    );
    assert_eq!(shadow_conflicts[0].existing_action, SHOW_LINKS);
    assert_eq!(shadow_conflicts[0].existing_sequence, seq("Ctrl+K"));
    assert_eq!(shadow_conflicts[0].existing_scope, Scope::Review);
    assert!(
        registry
            .edited(HotkeyEdit::Set(TOGGLE, seq("Ctrl+K Ctrl+S")))
            .unwrap_err()
            .to_string()
            .contains("review.showLinks")
    );

    // Disjoint scopes do NOT conflict: Launcher can bind Ctrl+K Ctrl+S while Review owns Ctrl+K.
    let disjoint = registry
        .edited(HotkeyEdit::Set(
            ActionId::FindRepository,
            seq("Ctrl+K Ctrl+S"),
        ))
        .unwrap();
    assert!(disjoint.has_chord_prefix(stroke("Ctrl+K"), HotkeyContext::Launcher));
    assert!(!disjoint.has_chord_prefix(stroke("Ctrl+K"), HotkeyContext::Review));
    assert_eq!(
        disjoint.resolve(seq("Ctrl+K"), HotkeyContext::Review),
        Some(SHOW_LINKS)
    );
    assert_eq!(
        disjoint.resolve(seq("Ctrl+K Ctrl+S"), HotkeyContext::Launcher),
        Some(ActionId::FindRepository)
    );

    // Two distinct chords sharing the same prefix coexist cleanly once the single-stroke prefix is unbound.
    let two_chords = registry
        .edited(HotkeyEdit::Remove(SHOW_LINKS, None))
        .unwrap()
        .edited(HotkeyEdit::Set(TOGGLE, seq("Ctrl+K Ctrl+S")))
        .unwrap()
        .edited(HotkeyEdit::Set(ADVANCE, seq("Ctrl+K B")))
        .unwrap();
    assert!(two_chords.has_chord_prefix(stroke("Ctrl+K"), HotkeyContext::Review));
    assert_eq!(
        two_chords.resolve(seq("Ctrl+K Ctrl+S"), HotkeyContext::Review),
        Some(TOGGLE)
    );
    assert_eq!(
        two_chords.resolve(seq("Ctrl+K B"), HotkeyContext::Review),
        Some(ADVANCE)
    );

    // Rebinding single-stroke Ctrl+K now reports prefix-shadow conflicts against both chords.
    let reverse_conflicts = two_chords.conflicts_for(SHOW_LINKS, seq("Ctrl+K"), None);
    assert_eq!(reverse_conflicts.len(), 2);
    assert!(
        reverse_conflicts
            .iter()
            .all(|conflict| conflict.kind == KeySequenceConflictKind::PrefixShadow)
    );
    let show_links_err = two_chords
        .edited(HotkeyEdit::Set(SHOW_LINKS, seq("Ctrl+K")))
        .unwrap_err()
        .to_string();
    assert!(
        show_links_err.contains("shadowed by") && show_links_err.contains("review.showLinks"),
        "unexpected error: {show_links_err}"
    );
    // An action later in ACTIONS attempting to bind the prefix hits the "shadows chord" branch.
    let advance_err = two_chords
        .edited(HotkeyEdit::Set(
            ActionId::Reader(ReviewAction::CopyFullPath),
            seq("Ctrl+K"),
        ))
        .unwrap_err()
        .to_string();
    assert!(
        advance_err.contains("shadows chord") && advance_err.contains("review.copyFullPath"),
        "unexpected error: {advance_err}"
    );

    // Replacing an action's own binding with the same sequence does not self-conflict.
    assert_eq!(
        two_chords.conflicts_for(TOGGLE, seq("Ctrl+K Ctrl+S"), Some(seq("Ctrl+K Ctrl+S"))),
        Vec::new()
    );
}

#[test]
fn chord_dispatcher_handles_prefix_match_mismatch_cancel_and_timeout() {
    let registry = HotkeyRegistry::default()
        .edited(HotkeyEdit::Remove(SHOW_LINKS, None))
        .unwrap()
        .edited(HotkeyEdit::Set(TOGGLE, seq("Ctrl+K Ctrl+S")))
        .unwrap()
        .edited(HotkeyEdit::Set(ADVANCE, seq("G G")))
        .unwrap();
    let timeout = Duration::from_millis(1800);
    let mut dispatcher = ChordDispatcher::new(timeout);
    let t0 = Instant::now();

    let feed = |dispatcher: &mut ChordDispatcher, text: &str, now: Instant| {
        dispatcher.feed(
            stroke(text),
            now,
            |sequence| registry.resolve(sequence, HotkeyContext::Review),
            |prefix| registry.has_chord_prefix(prefix, HotkeyContext::Review),
        )
    };

    // Prefix enters pending state with VS Code-style status text.
    assert_eq!(
        feed(&mut dispatcher, "Ctrl+K", t0),
        ChordDispatchOutcome::Pending(stroke("Ctrl+K"))
    );
    assert!(dispatcher.is_pending());
    assert_eq!(
        dispatcher.status_message(t0).as_deref(),
        Some("Waiting for second key of chord (Ctrl+K …)")
    );

    // Matching second stroke resolves the chord and clears pending state.
    assert_eq!(
        feed(&mut dispatcher, "Ctrl+S", t0 + Duration::from_millis(400)),
        ChordDispatchOutcome::Matched(TOGGLE)
    );
    assert!(!dispatcher.is_pending());
    assert_eq!(
        dispatcher.status_message(t0 + Duration::from_millis(400)),
        None
    );

    // Mismatched second stroke consumes and resets pending state.
    assert_eq!(
        feed(&mut dispatcher, "G", t0 + Duration::from_secs(1)),
        ChordDispatchOutcome::Pending(stroke("G"))
    );
    assert_eq!(
        feed(&mut dispatcher, "J", t0 + Duration::from_millis(1200)),
        ChordDispatchOutcome::CancelledMismatch {
            prefix: stroke("G"),
            second: stroke("J"),
        }
    );
    assert!(!dispatcher.is_pending());
    assert_eq!(
        dispatcher
            .status_message(t0 + Duration::from_millis(1300))
            .as_deref(),
        Some("(G J) is not bound")
    );

    // Timeout clears pending chord automatically before the next stroke.
    let t2 = t0 + Duration::from_secs(5);
    assert_eq!(
        feed(&mut dispatcher, "Ctrl+K", t2),
        ChordDispatchOutcome::Pending(stroke("Ctrl+K"))
    );
    assert!(!dispatcher.expire_if_needed(t2 + Duration::from_millis(1799)));
    assert!(dispatcher.is_pending());
    assert!(dispatcher.expire_if_needed(t2 + timeout));
    assert!(!dispatcher.is_pending());
    assert_eq!(dispatcher.status_message(t2 + timeout), None);

    // Escape / manual cancel clears pending state cleanly.
    let t3 = t2 + Duration::from_secs(2);
    assert_eq!(
        feed(&mut dispatcher, "G", t3),
        ChordDispatchOutcome::Pending(stroke("G"))
    );
    assert!(dispatcher.cancel());
    assert!(!dispatcher.cancel());
    assert!(!dispatcher.is_pending());
}

#[test]
fn key_sequence_recorder_transitions_for_editor_and_search_modes() {
    // Editor mode: records 1 stroke, optionally 2nd stroke, then pauses; Escape clears first then cancels.
    let mut editor = KeySequenceRecorder::new_editor();
    assert!(editor.is_recording());
    assert_eq!(editor.sequence(), None);
    let mods = KeyModifiersState {
        ctrl: true,
        shift: true,
        ..KeyModifiersState::NONE
    };
    editor.set_held_modifiers(mods);
    assert_eq!(
        editor.held_modifiers().preview_label().as_deref(),
        Some("Ctrl+Shift+…")
    );
    assert!(editor.record_stroke(stroke("Ctrl+K")));
    assert_eq!(editor.sequence(), Some(seq("Ctrl+K")));
    assert!(editor.is_recording());
    assert!(editor.record_stroke(stroke("Ctrl+S")));
    assert_eq!(editor.sequence(), Some(seq("Ctrl+K Ctrl+S")));
    assert!(!editor.is_recording());
    assert!(!editor.record_stroke(stroke("B")));
    assert_eq!(editor.handle_escape(), RecorderEscapeAction::Cleared);
    assert!(editor.is_recording());
    assert_eq!(editor.sequence(), None);
    assert_eq!(editor.handle_escape(), RecorderEscapeAction::Cancelled);
    assert!(!editor.is_recording());

    // Search mode: restarts cleanly on a 3rd stroke so users can keep testing shortcuts.
    let mut search = KeySequenceRecorder::new_search();
    assert!(!search.is_recording());
    search.start();
    assert!(search.record_stroke(stroke("Ctrl+K")));
    assert_eq!(search.sequence(), Some(seq("Ctrl+K")));
    assert!(search.record_stroke(stroke("Ctrl+S")));
    assert_eq!(search.sequence(), Some(seq("Ctrl+K Ctrl+S")));
    assert!(search.is_recording());
    assert!(search.record_stroke(stroke("Shift+B")));
    assert_eq!(search.sequence(), Some(seq("Shift+B")));
    search.stop();
    assert!(!search.is_recording());
    assert_eq!(search.sequence(), Some(seq("Shift+B")));
}

#[test]
fn overwrite_alternate_remove_reset_and_conflicting_order() {
    let registry = HotkeyRegistry::default();
    let alternates = registry
        .edited(HotkeyEdit::Add(TOGGLE, seq("J")))
        .unwrap()
        .edited(HotkeyEdit::Change(TOGGLE, seq("V"), seq("L")))
        .unwrap();
    assert_eq!(alternates.keys(TOGGLE), &[seq("L"), seq("J")]);
    let single = alternates
        .edited(HotkeyEdit::Remove(TOGGLE, Some(seq("J"))))
        .unwrap();
    assert_eq!(single.keys(TOGGLE), &[seq("L")]);
    let unbound = single.edited(HotkeyEdit::Remove(TOGGLE, None)).unwrap();
    assert!(unbound.is_overridden(TOGGLE));
    assert_eq!(unbound.keys(TOGGLE), []);
    assert_eq!(
        unbound.edited(HotkeyEdit::Reset(Some(TOGGLE))).unwrap(),
        registry
    );
    assert_eq!(unbound.edited(HotkeyEdit::Reset(None)).unwrap(), registry);
    assert!(
        registry
            .edited(HotkeyEdit::Set(TOGGLE, seq("Ctrl+B")))
            .unwrap_err()
            .to_string()
            .contains("shell.toggleTabLabels")
    );
    let mut file = unbound
        .edited(HotkeyEdit::Set(ADVANCE, seq("V")))
        .unwrap()
        .file();
    file.overrides
        .iter_mut()
        .find(|o| o.action == TOGGLE.name())
        .unwrap()
        .keys = vec!["v".into()];
    let conflict = HotkeyRegistry::from_file(file.clone())
        .unwrap_err()
        .to_string();
    file.overrides.reverse();
    assert_eq!(
        HotkeyRegistry::from_file(file).unwrap_err().to_string(),
        conflict
    );
    assert!(conflict.contains(TOGGLE.name()) && conflict.contains(ADVANCE.name()));
}

#[test]
fn store_round_trip_and_guarded_external_edits() {
    let dir = tempdir().unwrap();
    let store = HotkeyStore::new(&AppHome(dir.path().to_path_buf()));
    let before = store.load().unwrap().source.revision();
    assert!(!store.path.exists());
    let first = store
        .apply(HotkeyEdit::Set(TOGGLE, seq("ctrl+j")), Some(&before))
        .unwrap();
    assert_eq!(first.registry, store.load().unwrap().registry);

    // Chords round-trip through keybindings.json cleanly.
    let with_chord = store
        .apply(
            HotkeyEdit::Add(TOGGLE, seq("g g")),
            Some(&first.source.revision()),
        )
        .unwrap();
    assert_eq!(
        with_chord.registry.keys(TOGGLE),
        &[seq("Ctrl+J"), seq("G G")]
    );
    assert_eq!(store.load().unwrap().registry, with_chord.registry);

    let external =
        br#"{"schema_version":1,"overrides":[{"action":"review.toggleReviewed","keys":["X"]}]}"#;
    AtomicFileWriter::replace_atomically(&store.path, external).unwrap();
    assert!(
        store
            .apply(
                HotkeyEdit::Remove(TOGGLE, None),
                Some(&with_chord.source.revision()),
            )
            .unwrap_err()
            .to_string()
            .contains("changed on disk")
    );
    assert_eq!(fs::read(&store.path).unwrap(), external);
    let merged = store
        .apply(HotkeyEdit::Add(ADVANCE, seq("J")), None)
        .unwrap();
    assert_eq!(merged.registry.keys(TOGGLE), &[seq("X")]);
    fs::write(&store.path, b"{").unwrap();
    assert!(
        store
            .apply(HotkeyEdit::Reset(None), None)
            .unwrap_err()
            .to_string()
            .contains("Invalid keybindings.json")
    );
    assert_eq!(fs::read(&store.path).unwrap(), b"{");
}
