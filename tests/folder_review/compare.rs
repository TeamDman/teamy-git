use super::source;
use std::path::Path;
use std::process::Command;
use std::process::Output;
use teamy_git::domain::ChangeOverlap;
use teamy_git::domain::ReviewStatus;
use teamy_git::operations::FilesListReport;
use teamy_git::operations::SessionCompareReport;
use tempfile::TempDir;

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_teamy-git"))
        .current_dir(root)
        .env("TEAMY_GIT_HOME", root.join("home"))
        .env("TEAMY_GIT_CACHE", root.join("cache"))
        .args(["--output-format", "json"])
        .args(args)
        .output()
        .unwrap()
}

fn ok(root: &Path, args: &[&str]) -> Vec<u8> {
    let output = run(root, args);
    assert!(
        output.status.success(),
        "{:?}: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn fixture(root: &Path) {
    for id in ["a", "b", "c"] {
        let base = format!("{id}/base");
        let head = format!("{id}/head");
        source(
            root,
            &base,
            &[("src/Logic.java", b"old\n"), ("moved", b"renamed file\n")],
        );
        source(
            root,
            &head,
            &[
                (
                    "src/Logic.java",
                    if id == "c" { b"new\r\n" } else { b"new\n" },
                ),
                ("common", b"renamed file\n"),
            ],
        );
        if id != "c" {
            source(root, &head, &[("image.bin", &[0, 14, 9])]);
        }
        if id == "a" {
            source(root, &base, &[("gone.txt", b"old file\n")]);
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
fn compare_groups_pinned_content_before_filtering_and_keeps_marks_independent() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    fixture(root);
    let args = [
        "session",
        "compare",
        "--session",
        "a",
        "--session",
        "b",
        "--session",
        "c",
    ];
    let compare = |filter: &[&str]| {
        facet_json::from_slice::<SessionCompareReport>(&ok(root, &[&args[..], filter].concat()))
            .unwrap()
    };
    let report = compare(&[]);
    assert_eq!(
        (
            report.file_count,
            report.total_paths,
            report.distinct_changes,
            report.reviewed_changes
        ),
        (9, 4, 5, 0)
    );
    assert_eq!(
        (
            report.common_paths,
            report.subset_paths,
            report.unique_paths,
            report.different_paths
        ),
        (1, 1, 1, 1)
    );
    assert_eq!(
        report.paths.iter().map(|p| p.overlap).collect::<Vec<_>>(),
        [
            ChangeOverlap::Common,
            ChangeOverlap::Unique,
            ChangeOverlap::Subset,
            ChangeOverlap::Different
        ]
    );
    assert_eq!(compare(&["--query", "MOVED"]).paths, report.paths[..1]);
    assert_eq!(
        compare(&["--offset", "1", "--limit", "2"]).paths,
        report.paths[1..3]
    );
    assert_eq!(compare(&["--offset", "12"]).paths, []);
    let group = compare(&[
        "--overlap",
        "different",
        "--query",
        r"SRC\logic",
        "--kind",
        "modified",
    ]);
    assert_eq!(group.matching_paths, 1);
    assert_eq!(group.paths.len(), 1);
    let versions = &group.paths[0].variants;
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].sessions.len(), 2);
    assert_eq!(versions[1].sessions[0].as_str(), "c");
    assert_eq!(versions[0].base_blob_id, versions[1].base_blob_id);
    assert_ne!(versions[0].head_blob_id, versions[1].head_blob_id);
    check_marks(root, compare);
    for suffix in [
        &["--session", "b"],
        &["--session", "missing"],
        &["--limit", "0"],
        &["--limit", "1001"],
    ] {
        assert!(
            !run(root, &[&args[..], &suffix[..]].concat())
                .status
                .success()
        );
    }
    assert!(!run(root, &args[..4]).status.success());
}

fn check_marks(root: &Path, compare: impl Fn(&[&str]) -> SessionCompareReport) {
    ok(
        root,
        &[
            "session",
            "mark",
            "--session",
            "a",
            "--if-revision",
            "1",
            "--status",
            "reviewed",
            "--path",
            "src/Logic.java",
            "--path",
            "common",
        ],
    );
    let unseen = compare(&["--unseen"]);
    assert_eq!((unseen.reviewed_changes, unseen.matching_paths), (2, 3));
    let differing = unseen.paths.last().unwrap();
    assert_eq!(differing.variants.len(), 2);
    assert_eq!(differing.variants[0].reviewed_in[0].as_str(), "a");
    assert_eq!(differing.variants[1].reviewed_in, []);
    assert_eq!(compare(&["--unseen", "--overlap", "common"]).paths, []);
    let pending =
        facet_json::from_slice::<FilesListReport>(&ok(root, &["files", "list", "--session", "b"]))
            .unwrap();
    assert!(
        pending
            .files
            .iter()
            .all(|f| f.status == ReviewStatus::Pending)
    );
}
