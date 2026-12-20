use super::ok;
use super::run;
use super::source;
use std::fs;
use std::path::Path;
use teamy_git::domain::DiffSide;
use teamy_git::domain::PinnedEntryKind;
use teamy_git::operations::FilesBrowseReport;
use teamy_git_fixtures::commit;
use teamy_git_fixtures::init;
use teamy_git_fixtures::snapshot;
use tempfile::TempDir;

fn browse(root: &Path, args: &[&str]) -> FilesBrowseReport {
    let args = [&["files", "browse", "--session", "book"][..], args].concat();
    facet_json::from_slice(&ok(root, &args)).unwrap()
}

#[test]
fn browse_walks_only_pinned_tree_entries_and_preserves_nested_page_numbers() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = root.join("docs");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    source(
        root,
        "docs",
        &[
            ("a.md", b"text"),
            ("src/child/read.md", b"pinned"),
            ("src/main.rs", b"head"),
            ("src/sub/file.md", b"unchanged"),
            ("src-old/ignored.md", b"other path"),
        ],
    );
    let base = commit(&repo);
    fs::write(repo.join("a.md"), b"updated").unwrap();
    let head = commit(&repo);
    ok(
        root,
        &[
            "review",
            "open",
            "--session",
            "book",
            "--repo",
            "docs",
            "--base",
            &base,
            "--head",
            &head,
        ],
    );
    fs::write(repo.join("src/local"), b"not committed").unwrap();
    let before = snapshot(&repo);
    let tree = browse(root, &[]);
    assert_eq!(tree.match_count, 3);
    assert_eq!(tree.head.as_str(), head);
    assert_eq!(tree.side, DiffSide::Head);
    assert_eq!(tree.commit.as_str(), head);
    let old = browse(root, &["--side", "base"]);
    assert_eq!(old.commit.as_str(), base);
    assert_eq!(old.head.as_str(), head);
    assert_eq!(old.side, DiffSide::Base);
    assert_eq!(old.entries[2].path, tree.entries[2].path);
    assert_ne!(old.entries[2].object_id, tree.entries[2].object_id);
    assert!(!tree.changed_paths_only);
    assert_eq!(tree.entries[0].kind, PinnedEntryKind::Directory);
    assert_eq!(tree.entries[2].path.as_str(), "a.md");
    let src = browse(root, &["--directory", "src"]);
    let paths = src
        .entries
        .iter()
        .map(|e| e.path.as_str())
        .collect::<Vec<_>>();
    assert_eq!(paths, ["src/child", "src/sub", "src/main.rs"]);
    let deep = browse(
        root,
        &[
            "--directory",
            "src",
            "--recursive",
            "--limit",
            "1",
            "--offset",
            "1",
        ],
    );
    assert_eq!(deep.entries[0].number, 2);
    assert_eq!(deep.entries[0].path.as_str(), "src/main.rs");
    assert_eq!(deep.match_count, 3);
    let terms = browse(root, &["--query", r"READ src\CHILD"]);
    assert!(terms.recursive);
    assert_eq!(terms.match_count, 1);
    let single = browse(root, &["--directory", "src/child"]);
    assert_eq!(single.entries, terms.entries);
    let all = browse(root, &["--recursive"]);
    assert_eq!(all.match_count, 5);
    let beyond = browse(root, &["--offset", "500", "--recursive"]);
    assert_eq!(beyond.entries.len(), 0);
    assert_eq!(beyond.match_count, 5);
    for args in [
        ["--directory", "../docs"],
        ["--directory", "a.md"],
        ["--directory", "missing"],
        ["--limit", "0"],
        ["--limit", "1001"],
    ] {
        assert!(
            !run(
                root,
                &[&["files", "browse", "--session", "book"][..], &args].concat()
            )
            .status
            .success()
        );
    }
    assert_eq!(snapshot(&repo), before);
}
