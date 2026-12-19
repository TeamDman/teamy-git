use super::ok;
use super::run;
use super::source;
use gix::hash::Kind;
use std::fs;
use teamy_git::operations::FilesListReport;
use teamy_git::operations::ReviewOpenReport;
use teamy_git_fixtures::annotated_tag;
use teamy_git_fixtures::commit;
use teamy_git_fixtures::init_with_hash;
use teamy_git_fixtures::snapshot;
use tempfile::TempDir;

#[test]
fn a_git_subtree_can_be_reviewed_against_a_folder_without_reading_a_dirty_checkout() {
    for hash in [Kind::Sha1, Kind::Sha256] {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let repo = root.join("repo");
        fs::create_dir(&repo).unwrap();
        init_with_hash(&repo, hash);
        source(
            root,
            "repo/pkg/src",
            &[
                ("nested/change", b"old\n"),
                ("same", b"same\n"),
                ("gone", b"removed"),
            ],
        );
        source(root, "repo/pkg/src2", &[("excluded", b"outside")]);
        let original = commit(&repo);
        annotated_tag(&repo, "previous");
        source(
            root,
            "repo/pkg/src",
            &[("nested/change", b"new\n"), ("dirty", b"dirty")],
        );
        let _newer = commit(&repo);
        source(root, "repo/pkg/src", &[("untracked", b"untracked")]);
        source(
            root,
            "projection",
            &[
                ("nested/change", b"new\n"),
                ("same", b"same\n"),
                ("added", b"added\n"),
            ],
        );
        let git_before = snapshot(&repo);
        let files_before = snapshot(&root.join("projection"));
        let report = facet_json::from_slice::<ReviewOpenReport>(&ok(
            root,
            &[
                "review",
                "folders",
                "--base",
                "repo",
                "--head",
                "projection",
                "--base-commit",
                "previous",
                "--base-prefix",
                r"pkg\src",
                "--session",
                "check",
            ],
        ))
        .unwrap();
        let info = report.source.folders.unwrap().base_git.unwrap();
        assert_eq!(info.commit.as_str(), original);
        assert_eq!(info.revision, "previous");
        assert_eq!(info.prefix.unwrap().as_str(), "pkg/src");
        assert_eq!(report.file_count, 3);
        assert_eq!(snapshot(&repo), git_before);
        assert_eq!(snapshot(&root.join("projection")), files_before);
        let changes = || {
            facet_json::from_slice::<FilesListReport>(&ok(
                root,
                &["files", "list", "--session", "check"],
            ))
            .unwrap()
        };
        let before = changes();
        assert_eq!(
            before
                .files
                .iter()
                .map(|f| f.path.as_str())
                .collect::<Vec<_>>(),
            ["added", "gone", "nested/change"]
        );
        fs::rename(&repo, root.join("no-git")).unwrap();
        fs::rename(root.join("projection"), root.join("no-projection")).unwrap();
        assert_eq!(before, changes());
    }
}

#[test]
fn a_git_base_can_select_the_whole_commit_and_never_silently_drops_a_bad_prefix() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    init_with_hash(&repo, Kind::Sha1);
    source(root, "repo", &[("a", b"one"), ("empty", b"")]);
    let id = commit(&repo);
    source(root, "projection", &[("a", b"two"), ("empty", b"")]);
    let args = [
        "review",
        "folders",
        "--base",
        "repo",
        "--head",
        "projection",
    ];
    for invalid in [
        &["--base-prefix", "foo"][..],
        &["--base-commit", "unknown-tag"],
        &["--base-commit", "HEAD", "--base-prefix", "missing"],
        &["--base-commit", "HEAD", "--base-prefix", "a"],
        &["--base-commit", "HEAD", "--base-prefix", "../repo"],
        &["--base-commit", "HEAD", "--base-prefix", "/a"],
        &["--base-commit", "HEAD", "--pair", "a"],
    ] {
        assert!(
            !run(root, &[&args[..], invalid].concat()).status.success(),
            "{invalid:?}"
        );
    }
    let out = facet_json::from_slice::<ReviewOpenReport>(&ok(
        root,
        &[&args[..], &["--base-commit", &id]].concat(),
    ))
    .unwrap();
    assert_eq!(out.file_count, 1);
    assert!(
        out.source
            .folders
            .unwrap()
            .base_git
            .unwrap()
            .prefix
            .is_none()
    );
}
