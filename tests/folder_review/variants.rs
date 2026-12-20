use super::DiffSide;
use super::FilesVariantsReport;
use super::LineEnding;
use super::TempDir;
use super::ok;
use super::run;
use super::source;
use std::fs;
use std::path::Path;

const FILE: &str = "src/Rules.java";

fn setup(root: &Path) {
    for id in ["older", "newer"] {
        let base = format!("{id}/base");
        let head = format!("{id}/head");
        let older = id == "older";
        let original = if older {
            "before.java"
        } else {
            "previous.java"
        };
        source(
            root,
            &base,
            &[
                (FILE, b"class Rules {}\n"),
                (original, b"renamed object\n"),
                ("gone.txt", b"before removal\n"),
                ("only-in-old.txt", b"unchanged\n"),
            ],
        );
        source(
            root,
            &head,
            &[
                (
                    FILE,
                    if older {
                        "// café\r\nclass Rules { int apples = 2; }\r\n// end".as_bytes()
                    } else {
                        "// café\r\nclass Rules { int apples = 3; }\n// end".as_bytes()
                    },
                ),
                ("after.java", b"renamed object\n"),
                ("binary.bin", &[2, 0]),
                ("invalid.bin", &[255, 254]),
                ("large.txt", &vec![b'a'; 2 * 1024 * 1024 + 1]),
                ("long.txt", &vec![b'\n'; 100_001]),
                (
                    "only-in-old.txt",
                    if older { b"modified\n" } else { b"unchanged\n" },
                ),
            ],
        );
        if !older {
            source(root, &head, &[("gone.txt", b"")]);
        }
        ok(
            root,
            &[
                "review",
                "folders",
                "--base",
                &base,
                "--head",
                &head,
                "--session",
                id,
            ],
        );
    }
}

#[test]
fn compares_class_additions_and_deletions_in_both_directions() {
    use teamy_git::domain::JarKind;
    use teamy_git_jar::fixtures::jar;
    use teamy_git_jar::fixtures::review_jar;
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    fs::write(root.join("full.jar"), review_jar(false).unwrap()).unwrap();
    fs::write(
        root.join("empty.jar"),
        jar(&[("assets/notice.txt", b"unchanged file")]).unwrap(),
    )
    .unwrap();
    for (id, base, head) in [
        ("older", "empty.jar", "full.jar"),
        ("newer", "full.jar", "empty.jar"),
    ] {
        ok(
            root,
            &[
                "review",
                "jars",
                "--base",
                base,
                "--head",
                head,
                "--session",
                id,
            ],
        );
    }
    let heads = diff(root, "demo/Counter.class", &[]);
    assert_eq!(heads.summary.jar.unwrap().kind, JarKind::ClassRemoved);
    assert!(heads.summary.left.line_count > 0);
    assert_eq!(heads.summary.right.line_count, 0);
    assert!(!heads.same_entry);
    let bases = diff(
        root,
        "demo/Counter.class",
        &["--side", "base", "--class-view", "raw"],
    );
    assert_eq!(bases.summary.jar.unwrap().kind, JarKind::ClassAdded);
    assert!(bases.summary.right.line_count > 0);
    assert_eq!(bases.summary.left.line_count, 0);
    assert!(!bases.same_entry);
}

fn setup_jars(root: &Path) {
    use teamy_git_jar::fixtures::review_jar;
    use teamy_git_jar::fixtures::variant_jar;
    fs::write(root.join("base.jar"), review_jar(false).unwrap()).unwrap();
    for (id, payload) in [
        ("older", review_jar(true).unwrap()),
        ("newer", variant_jar().unwrap()),
    ] {
        fs::write(root.join("head.jar"), payload).unwrap();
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
    // A later build must never replace the pinned payloads.
    fs::write(root.join("head.jar"), b"not a JAR").unwrap();
    fs::write(root.join("base.jar"), b"not a JAR").unwrap();
}

#[test]
fn compares_pinned_class_versions_by_descriptor_and_raw_payload() {
    use teamy_git::domain::ClassView;
    use teamy_git::domain::JarKind;
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    setup_jars(root);
    let selected = diff(
        root,
        "demo/Counter.class",
        &[
            "--method",
            "value",
            "--descriptor",
            "(I)I",
            "--split",
            "--context",
            "1",
        ],
    );
    let info = &selected.summary;
    let class = selected.class.as_ref().unwrap();
    assert_eq!(class.selection.method.as_ref().unwrap().descriptor, "(I)I");
    assert_eq!(info.jar.as_ref().unwrap().kind, JarKind::Bytecode);
    assert!(!selected.same_entry);
    assert_eq!(class.methods.len(), 1);
    assert!(!class.truncated);
    assert!(selected.split_rows.is_some());
    assert!(
        selected
            .lines
            .iter()
            .all(|l| l.base_bytes.is_none() && l.head_bytes.is_none())
    );
    assert!(selected.lines.iter().any(|l| l.text.contains("iconst_2")));
    assert!(selected.lines.iter().any(|l| l.text.contains("iconst_3")));
    let raw = diff(root, "demo/Counter.class", &["--class-view", "raw"]);
    assert_eq!(raw.class.unwrap().selection.view, ClassView::Raw);
    assert_eq!(raw.summary.jar, info.jar);
    assert!(
        raw.lines
            .iter()
            .any(|l| l.text.contains("Changed class bytes"))
    );
    let same = diff(root, "demo/Counter.class", &["--side", "base"]);
    assert_eq!(same.summary.jar.unwrap().kind, JarKind::Unchanged);
    assert!(same.same_entry);
    assert_eq!(same.summary.change_count, 0);
    let shifted = diff(root, "demo/Shifted.class", &[]);
    let change = shifted.summary.jar.unwrap();
    assert_eq!(change.kind, JarKind::LineNumbersOnly);
    assert_eq!(change.proven_line_cells, 3);
    assert!(!shifted.same_entry);
    let config = diff(root, "assets/config.json", &[]);
    assert!(config.class.is_none());
    assert!(config.lines.iter().any(|l| l.head_bytes.is_some()));
}

#[test]
fn variants_reject_incompatible_views_and_unchanged_overloads() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    setup_jars(root);
    let review = [
        "files", "variants", "--left", "older", "--right", "newer", "--path",
    ];
    for (flags, expected) in [
        (
            &["demo/Counter.class", "--class-view", "source"][..],
            "single review",
        ),
        (&["demo/Counter.class", "--method", "value"], "--descriptor"),
        (
            &[
                "demo/Counter.class",
                "--method",
                "value",
                "--descriptor",
                "()I",
            ],
            "No changed method",
        ),
        (&["assets/config.json", "--class-view", "raw"], ".class"),
    ] {
        let output = run(root, &[&review[..], flags].concat());
        let message = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && message.contains(expected),
            "{message}"
        );
    }
}

fn diff(root: &Path, path: &str, flags: &[&str]) -> FilesVariantsReport {
    let result = ok(
        root,
        &[
            &[
                "files", "variants", "--left", "older", "--right", "newer", "--path", path,
            ][..],
            flags,
        ]
        .concat(),
    );
    facet_json::from_slice(&result).unwrap()
}

#[test]
fn compares_pinned_heads_or_merge_bases_and_preserves_exact_lines() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    setup(root);
    fs::write(root.join("older/head").join(FILE), "regenerated").unwrap();
    let before = ok(root, &["session", "list"]);
    let report = diff(root, FILE, &["--split", "--syntax", "--context", "0"]);
    let summary = &report.summary;
    assert!(!report.same_entry);
    assert_eq!(summary.side, DiffSide::Head);
    assert_eq!(summary.left.session_id.as_str(), "older");
    assert_eq!(summary.right.session_id.as_str(), "newer");
    assert_ne!(summary.left.blob_id, summary.right.blob_id);
    assert_eq!((summary.left.line_count, summary.right.line_count), (3, 3));
    assert_eq!(
        (
            summary.change_count,
            summary.added_line_count,
            summary.deleted_line_count
        ),
        (1, 1, 1)
    );
    assert_eq!(report.lines.len(), 2);
    let a = &report.lines[0];
    let b = &report.lines[1];
    assert_eq!((a.base_line, b.head_line), (Some(2), Some(2)));
    assert_eq!(a.ending, LineEnding::Crlf);
    assert_eq!(b.ending, LineEnding::Lf);
    assert_eq!(a.base_bytes.as_ref().unwrap().start, "// café\r\n".len());
    assert!(!a.syntax.is_empty() && !b.syntax.is_empty());
    assert!(a.inline.as_ref().unwrap().ending_changed);
    assert!(a.text.ends_with("2; }") && b.text.ends_with("3; }"));
    let rows = report.split_rows.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].base_index, rows[0].head_index), (Some(0), Some(1)));
    let full = diff(root, FILE, &[]);
    assert_eq!(full.lines.last().unwrap().ending, LineEnding::Missing);
    assert_eq!(full.lines.len(), 4);
    let base = diff(root, FILE, &["--side", "base"]);
    assert_eq!(base.summary.side, DiffSide::Base);
    assert!(base.same_entry);
    assert_eq!(base.summary.change_count, 0);
    assert_eq!(base.lines[0].text, "class Rules {}");
    assert_eq!(before, ok(root, &["session", "list"]));
}

#[test]
fn renames_use_original_paths_and_absent_files_differ_from_empty_files() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    setup(root);
    let head = diff(root, "after.java", &[]);
    assert!(head.same_entry);
    let originals = diff(root, "after.java", &["--side", "base"]);
    let summary = originals.summary;
    assert_eq!(summary.left.path.as_str(), "before.java");
    assert_eq!(summary.right.path.as_str(), "previous.java");
    assert_eq!(summary.left.blob_id, summary.right.blob_id);
    assert_eq!(summary.change_count, 0);
    assert!(!originals.same_entry);
    let gone = diff(root, "gone.txt", &["--split"]);
    assert_eq!(gone.lines, []);
    assert!(gone.summary.left.blob_id.is_none());
    assert!(gone.summary.right.blob_id.is_some());
    assert!(gone.summary.left.mode.is_none() && gone.summary.right.mode.is_some());
    assert!(!gone.same_entry);
}

#[test]
fn refuses_ambiguous_or_unavailable_version_comparisons() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    setup(root);
    for (right, path, expected) in [
        ("older", FILE, "different review sessions"),
        ("newer", "only-in-old.txt", "changed file"),
        ("newer", "binary.bin", "binary"),
        ("newer", "invalid.bin", "UTF-8"),
        ("newer", "large.txt", "byte preview limit"),
        ("newer", "long.txt", "line comparison limit"),
    ] {
        let result = run(
            root,
            &[
                "files", "variants", "--left", "older", "--right", right, "--path", path,
            ],
        );
        let message = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && message.contains(expected),
            "{path}: {message}"
        );
    }
}
