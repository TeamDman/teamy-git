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
