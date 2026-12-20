use super::ok;
use super::run;
use super::source;
use std::fs;
use std::path::Path;
use teamy_git::domain::JarKind;
use teamy_git::domain::MethodCoverage;
use teamy_git::domain::MethodKind;
use teamy_git::operations::SessionMethodsReport;
use teamy_git_jar::fixtures::counter;
use teamy_git_jar::fixtures::jar;
use teamy_git_jar::fixtures::literal_counter;
use teamy_git_jar::fixtures::shifted;
use tempfile::TempDir;

const COUNTER: &str = "demo/Counter.class";
const MOVED: &str = "demo/Shifted.class";
const PAIR: &[&str] = &["--session", "one", "--session", "two"];

fn counter_with_both_changes() -> Vec<u8> {
    let mut b = literal_counter(43, true);
    let at = b
        .windows(4)
        .position(|p| p == [0x1a, 4, 0x60, 0xac])
        .unwrap();
    b[at + 1] = 6;
    b
}

fn sessions(root: &Path) {
    for (id, a, b) in [
        ("one", counter(false), counter(true)),
        (
            "two",
            literal_counter(42, false),
            counter_with_both_changes(),
        ),
        ("unknown", vec![0, 1], vec![0, 2]),
        ("other", counter(false), counter(false)),
    ] {
        for (name, contents, moved) in [("base.jar", &a, false), ("head.jar", &b, true)] {
            let data = jar(&[(COUNTER, contents), (MOVED, &shifted(moved))]).unwrap();
            fs::write(root.join(name), data).unwrap();
        }
        ok(
            root,
            &[
                "review",
                "jars",
                "--base",
                "base.jar",
                "--head",
                "head.jar",
                "--session",
                id,
            ],
        );
    }
    fs::write(root.join("base.jar"), b"rebuilt").unwrap();
    fs::write(root.join("head.jar"), b"rebuilt").unwrap();
}

fn listing(root: &Path, path: &str, flags: &[&str]) -> SessionMethodsReport {
    facet_json::from_slice(&ok(
        root,
        &[&["session", "methods", "--path", path][..], PAIR, flags].concat(),
    ))
    .unwrap()
}

#[test]
fn groups_overloads_by_name_and_descriptor_preserving_original_changes() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    sessions(root);
    let before = ok(root, &["session", "list"]);
    let report = listing(root, COUNTER, &[]);
    assert_eq!(report.targets.len(), 2);
    assert_eq!(report.changed_classes, 2);
    assert_eq!(report.total_methods, 2);
    assert_eq!(report.method_changes, 3);
    assert_eq!(report.every_count, 1);
    let first = &report.methods[0];
    assert_eq!(first.method.name, "value");
    assert_eq!(first.method.descriptor, "(I)I");
    assert_eq!(first.signature, "(int) → int");
    assert_eq!(first.coverage, MethodCoverage::Every);
    assert_eq!(first.changes.len(), 2);
    assert!(first.changes.iter().all(|c| c.kind == MethodKind::Bytecode));
    assert_ne!(
        report.targets[0].head_blob_id,
        report.targets[1].head_blob_id
    );
    let partial = &report.methods[1];
    assert_eq!(partial.method.name, "value");
    assert_eq!(partial.method.descriptor, "()I");
    assert_eq!(partial.coverage, MethodCoverage::Subset);
    assert!(partial.change_in(&report.targets[0].session_id).is_none());
    assert_eq!(
        partial
            .change_in(&report.targets[1].session_id)
            .unwrap()
            .code_changes
            .reference_pc(),
        Some(0)
    );
    let every = listing(root, COUNTER, &["--coverage", "every"]);
    assert_eq!(every.matching_methods, 1);
    assert_eq!(every.methods, report.methods[..1]);
    let matching = listing(
        root,
        COUNTER,
        &["--coverage", "subset", "--query", "VALUE symbols CHANGED"],
    );
    assert_eq!(matching.methods, report.methods[1..]);
    let page = listing(root, COUNTER, &["--limit", "1", "--offset", "1"]);
    assert_eq!(page.matching_methods, 2);
    assert_eq!(page.methods, matching.methods);
    let line = listing(root, MOVED, &["--query", "line numbers"]);
    assert_eq!(line.every_count, 2);
    assert_eq!(line.matching_methods, 2);
    assert!(
        line.methods
            .iter()
            .flat_map(|m| &m.changes)
            .all(|c| c.kind == MethodKind::LineNumbersOnly && c.proven_line_cells > 0)
    );
    assert_eq!(before, ok(root, &["session", "list"]));
}

#[test]
fn no_changed_entry_is_distinct_from_no_method_evidence() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    sessions(root);
    let report = listing(
        root,
        COUNTER,
        &["--session", "other", "--session", "unknown"],
    );
    assert_eq!(report.changed_classes, 3);
    assert_eq!(report.every_count, 0);
    let missing = &report.targets[2];
    assert_eq!(missing.jar, None);
    assert!(missing.base_blob_id.is_none() && missing.head_blob_id.is_none());
    let unreadable = &report.targets[3];
    assert_eq!(unreadable.jar.as_ref().unwrap().kind, JarKind::Unclassified);
    assert!(unreadable.jar.as_ref().unwrap().reason.is_some());
    assert_eq!(report.methods[0].changes.len(), 2);
    assert_eq!(report.methods[1].changes.len(), 1);
}

#[test]
fn rejects_repeated_or_mixed_sessions_and_bad_requests() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    sessions(root);
    source(root, "before", &[(COUNTER, b"old")]);
    source(root, "after", &[(COUNTER, b"new")]);
    ok(
        root,
        &[
            "review",
            "folders",
            "--base",
            "before",
            "--head",
            "after",
            "--session",
            "folder",
        ],
    );
    let args = ["session", "methods", "--session", "one", "--path"];
    for extra in [
        &[COUNTER][..],
        &[COUNTER, "--session", "one"],
        &[COUNTER, "--session", "folder"],
        &["other.class", "--session", "two"],
        &["other.txt", "--session", "two"],
        &[COUNTER, "--session", "two", "--limit", "0"],
    ] {
        let r = run(root, &[&args[..], extra].concat());
        assert!(!r.status.success(), "{extra:?}");
    }
}
