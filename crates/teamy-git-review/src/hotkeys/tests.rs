use super::*;
use crate::paths::AppHome;
use crate::store::AtomicFileWriter;
use std::collections::BTreeSet;
use std::fs;
use tempfile::tempdir;

fn key(text: &str) -> Chord {
    text.parse().unwrap()
}

const TOGGLE: ActionId = ActionId::Reader(ReviewAction::ToggleReviewed);
const ADVANCE: ActionId = ActionId::Reader(ReviewAction::MarkReviewedAndAdvance);

#[test]
fn catalog_round_trips_and_scopes_do_not_shadow() {
    let registry = HotkeyRegistry::default();
    let mut ids = BTreeSet::new();
    for spec in ACTIONS {
        assert!(ids.insert(spec.name));
        assert_eq!(spec.name.parse::<ActionId>().unwrap(), spec.id);
        assert_eq!(spec.id.name(), spec.name);
        assert_ne!(spec.id.display().1, "");
        for &name in spec.defaults {
            let chord = key(name);
            assert_eq!(chord.to_string(), name);
            assert_eq!(registry.resolve(chord, HotkeyContext::Blocked), None);
        }
    }
    assert_eq!(
        registry.resolve(key("V"), HotkeyContext::Review),
        Some(TOGGLE)
    );
    assert_eq!(
        registry.resolve(key("Shift+V"), HotkeyContext::Review),
        Some(ADVANCE)
    );
    assert_eq!(
        registry.resolve(key("Ctrl+T"), HotkeyContext::Review),
        Some(ActionId::Reader(ReviewAction::FindSymbol))
    );
    assert_eq!(
        registry.resolve(key("Ctrl+T"), HotkeyContext::Launcher),
        Some(ActionId::Shell(ShellAction::NewTab))
    );
    assert_eq!(
        registry.resolve(key("Ctrl+Enter"), HotkeyContext::Selection),
        Some(ActionId::Comment)
    );
    assert_eq!(
        registry.resolve(key("Ctrl+Enter"), HotkeyContext::Form),
        Some(ActionId::Submit)
    );
    assert_eq!(
        registry.resolve(key("Ctrl+Enter"), HotkeyContext::Review),
        None
    );
}

#[test]
fn canonical_keys_and_strict_schema() {
    assert_eq!(
        key(" Shift + Control + alt + j ").to_string(),
        "Ctrl+Alt+Shift+J"
    );
    assert_eq!(key("backtick"), key("`"));
    for text in [
        "Ctrl+V",
        "Ctrl+C",
        "Ctrl+X",
        "Shift+Delete",
        "Ctrl+Insert",
        "Ctrl+Shift+V",
    ] {
        assert!(
            HotkeyRegistry::default()
                .edited(HotkeyEdit::Set(TOGGLE, key(text)))
                .unwrap_err()
                .to_string()
                .contains("system clipboard")
        );
    }
    for bad in [
        "Escape",
        "Ctrl",
        "A+B",
        "Ctrl+Ctrl+F",
        "Alt++F",
        "Meta+X",
        "Ctrl+K Ctrl+J",
        "",
        "F25",
    ] {
        assert!(bad.parse::<Chord>().is_err(), "{bad}");
    }
    for invalid in [
        r#"{"schema_version":2,"overrides":[]}"#,
        r#"{"schema_version":1,"overrides":[],"typo":true}"#,
        r#"{"schema_version":1,"overrides":[{"action":"unknown.id","keys":[]}]}"#,
        r#"{"schema_version":1,"overrides":[{"action":"shell.newTab","keys":[]}]}"#,
        r#"{"schema_version":1,"overrides":[{"action":"review.toggleReviewed","key":"J"}]}"#,
        r#"{"schema_version":1,"overrides":[{"action":"review.toggleReviewed","keys":["J","j"]}]}"#,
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
fn overwrite_alternate_remove_reset_and_conflicting_order() {
    let registry = HotkeyRegistry::default();
    let alternates = registry
        .edited(HotkeyEdit::Add(TOGGLE, key("J")))
        .unwrap()
        .edited(HotkeyEdit::Change(TOGGLE, key("V"), key("L")))
        .unwrap();
    assert_eq!(alternates.keys(TOGGLE), &[key("L"), key("J")]);
    let single = alternates
        .edited(HotkeyEdit::Remove(TOGGLE, Some(key("J"))))
        .unwrap();
    assert_eq!(single.keys(TOGGLE), &[key("L")]);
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
            .edited(HotkeyEdit::Set(TOGGLE, key("Ctrl+B")))
            .unwrap_err()
            .to_string()
            .contains("shell.toggleTabLabels")
    );
    let mut file = unbound
        .edited(HotkeyEdit::Set(ADVANCE, key("V")))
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
        .apply(HotkeyEdit::Set(TOGGLE, key("ctrl+j")), Some(&before))
        .unwrap();
    assert_eq!(first.registry, store.load().unwrap().registry);
    let external =
        br#"{"schema_version":1,"overrides":[{"action":"review.toggleReviewed","keys":["X"]}]}"#;
    AtomicFileWriter::replace_atomically(&store.path, external).unwrap();
    assert!(
        store
            .apply(
                HotkeyEdit::Remove(TOGGLE, None),
                Some(&first.source.revision()),
            )
            .unwrap_err()
            .to_string()
            .contains("changed on disk")
    );
    assert_eq!(fs::read(&store.path).unwrap(), external);
    let merged = store
        .apply(HotkeyEdit::Add(ADVANCE, key("J")), None)
        .unwrap();
    assert_eq!(merged.registry.keys(TOGGLE), &[key("X")]);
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
