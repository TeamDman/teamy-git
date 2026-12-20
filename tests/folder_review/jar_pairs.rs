use super::ok;
use super::run;
use super::source;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::symlink;
#[cfg(windows)]
use std::os::windows::fs::symlink_dir;
use std::path::Path;
use teamy_cancellation::CancellationErrorExt;
use teamy_cancellation::CancellationToken;
use teamy_git::domain::JarKind;
use teamy_git::operations::FilesListReport;
use teamy_git::operations::ReviewBatchOperation;
use teamy_git::operations::ReviewBatchReport;
use teamy_git::operations::ReviewBatchRequest;
use teamy_git::operations::ReviewOpenReport;
use teamy_git::operations::ReviewPairsOperation;
use teamy_git::operations::ReviewPairsReport;
use teamy_git::paths::AppHome;
use teamy_git::store::SessionStore;
use teamy_git_jar::fixtures::jar;
use teamy_git_jar::fixtures::review_jar;
use tempfile::TempDir;

const BASE: &str = "builds/*/build/libs/older build.jar";
const HEAD: &str = "builds/*/build/libs/new.jar";
const PATHS: &[&str] = &["--base", BASE, "--head", HEAD];

fn builds(root: &Path) -> ReviewBatchRequest {
    let a = review_jar(false).unwrap();
    let b = review_jar(true).unwrap();
    for folder in ["mc-1", "mc-2", ".git"] {
        source(
            root,
            &format!("builds/{folder}/build/libs"),
            &[
                ("older build.jar", &a),
                ("new.jar", &b),
                ("newer.jar", b"ignore this invalid sibling"),
            ],
        );
    }
    source(
        root,
        "builds",
        &[
            ("base-only/build/libs/older build.jar", b"not opened"),
            ("head-only/build/libs/new.jar", b"not opened"),
            ("unrelated/libs/other.jar", b"ignored"),
        ],
    );
    ReviewBatchRequest {
        base: root.join(BASE),
        head: root.join(HEAD),
        pairs: vec![],
        all_sources: false,
    }
}

fn batch(root: &Path, flags: &[&str]) -> ReviewBatchReport {
    facet_json::from_slice(&ok(
        root,
        &[&["review", "batch"][..], PATHS, flags].concat(),
    ))
    .unwrap()
}

#[test]
fn discover_and_open_only_exact_built_artifacts() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    builds(root);
    let list = |flags: &[&str]| -> ReviewPairsReport {
        facet_json::from_slice(&ok(
            root,
            &[&["review", "pairs", "--jars"][..], PATHS, flags].concat(),
        ))
        .unwrap()
    };
    let report = list(&[]);
    assert_eq!(report.pairs.len(), 2);
    assert_eq!(report.jar_keys(&[], true).unwrap(), ["mc-1", "mc-2"]);
    assert_eq!(report.base_only, ["base-only"]);
    assert_eq!(report.head_only, ["head-only"]);
    assert_eq!(
        report.jars.as_ref().unwrap().base.as_str(),
        "build/libs/older build.jar"
    );
    assert!(
        report
            .resolve("mc-1")
            .unwrap_err()
            .to_string()
            .contains("review jars")
    );
    assert!(
        report
            .batch_keys(&[], true)
            .unwrap_err()
            .to_string()
            .contains("--all-jars")
    );
    assert_eq!(list(&["--query", "mc-2"]).pairs[0].name, "mc-2");
    assert!(!root.join("home/snapshots").exists());
    let opened: ReviewOpenReport = facet_json::from_slice(&ok(
        root,
        &[
            &["review", "jars", "--pair", "mc-2", "--session", "single"][..],
            PATHS,
        ]
        .concat(),
    ))
    .unwrap();
    let jars = opened.source.jars.unwrap();
    assert_eq!(jars.target.as_deref(), Some("mc-2"));
    assert_eq!(jars.counts.total(), 3);
    assert_eq!(jars.names(), ("older build.jar", "new.jar"));
    let files: FilesListReport =
        facet_json::from_slice(&ok(root, &["files", "list", "--session", "single"])).unwrap();
    assert!(files.files.iter().any(|f| {
        f.jar
            .as_ref()
            .is_some_and(|entry| entry.kind == JarKind::Bytecode)
    }));
    let ordered = batch(root, &["--jars", "--pair", "mc-2", "--pair", "mc-1"]);
    assert_eq!(ordered.reviews[0].pair, "mc-2");
    assert_eq!(ordered.file_count, 6);
    let all = batch(root, &["--all-jars"]);
    assert_eq!(all.reviews[0].pair, "mc-1");
    assert!(all.reviews.iter().all(|r| r.reused));
    assert_eq!(
        all.reviews[1].review.session_id,
        ordered.reviews[0].review.session_id
    );
}

#[test]
fn sample_builds_offer_sibling_versions_only_for_an_explicit_match() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    builds(root);
    let base = BASE.replace('*', "mc-1");
    let head = HEAD.replace('*', "mc-1");
    let sample = ["--base", &base, "--head", &head];
    let opened: ReviewOpenReport =
        facet_json::from_slice(&ok(root, &[&["review", "jars"][..], &sample].concat())).unwrap();
    assert_eq!(opened.source.jars.unwrap().target, None);
    let matched: ReviewPairsReport = facet_json::from_slice(&ok(
        root,
        &[&["review", "pairs", "--jars"][..], &sample].concat(),
    ))
    .unwrap();
    assert_eq!(matched.jar_keys(&[], true).unwrap(), ["mc-1", "mc-2"]);
    let siblings = |left: &str, right: &str| {
        ReviewPairsOperation::jar_siblings(Path::new(left), Path::new(right))
    };
    assert_eq!(
        siblings("a/mc-1/target/before.jar", "b/mc-1/target/after.jar"),
        Some((
            "a/*/target/before.jar".into(),
            "b/*/target/after.jar".into()
        ))
    );
    assert!(siblings(&base, &HEAD.replace('*', "mc-2")).is_none());
    assert!(siblings("foo/a.jar", "foo/b.jar").is_none());
    assert!(siblings("build/libs/a.jar", "build/libs/b.jar").is_none());
    assert_eq!(
        ReviewPairsOperation::jar_version(Path::new(&base)),
        Some("mc-1")
    );
    assert_eq!(
        ReviewPairsOperation::jar_version(Path::new(BASE)),
        Some("*")
    );
}

#[test]
fn prevent_aliases_traversal_and_folder_fallbacks_before_staging() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let request = builds(root);
    for bad in [
        "builds/**/older.jar",
        "builds/mc-*/older.jar",
        "builds/*/a*.jar",
        "builds/*/*/x.jar",
        "builds/*/../x.jar",
        "builds/*/.git/x.jar",
        "builds/*/app.zip",
        "builds/*/C:other.jar",
        "builds/no-placeholder/new.jar",
    ] {
        assert!(
            ReviewPairsOperation::jars(&root.join(bad), &request.head).is_err(),
            "{bad}"
        );
    }
    for flags in [
        &["jars"][..],
        &["jars", "--pair", "../mc-1"],
        &["batch", "--jars", "--pair", "mc-1", "--pair", "mc-1"],
        &["batch", "--pair", "mc-1", "--pair", "mc-2"],
        &["batch", "--jars", "--pair", "mc-1", "--pair", "base-only"],
        &["batch", "--jars", "--all-sources"],
        &["batch", "--all-jars", "--pair", "mc-1"],
        &["batch", "--all-jars", "--tag-prefix", "v"],
        &["pairs", "--jars", "--tag-prefix", "v"],
    ] {
        let out = run(root, &[&["review"][..], flags, PATHS].concat());
        assert!(!out.status.success(), "{flags:?}");
        assert!(!root.join("home/snapshots").exists());
    }
}

#[test]
fn unchanged_payloads_are_also_part_of_the_archive_identity() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    builds(root);
    let replace = |same: &[u8]| {
        for (path, value) in [(BASE, b'a'), (HEAD, b'b')] {
            fs::write(
                root.join(path.replace('*', "mc-2")),
                jar(&[("file", &[value]), ("same", same)]).unwrap(),
            )
            .unwrap();
        }
    };
    replace(b"1");
    let before = batch(root, &["--all-jars"]);
    let id = before.session_ids()[0].clone();
    ok(
        root,
        &[
            "session",
            "mark",
            "--session",
            id.as_str(),
            "--if-revision",
            "1",
            "--status",
            "reviewed",
            "--path",
            "demo/Counter.class",
        ],
    );
    replace(b"2");
    let after = batch(root, &["--all-jars"]);
    let first = &after.reviews[0];
    assert!(first.reused);
    assert_eq!(first.review.session_id, id);
    assert_ne!(
        first.review.session_revision,
        before.reviews[0].review.session_revision
    );
    let second = &after.reviews[1];
    assert!(!second.reused);
    assert_ne!(
        second.review.session_id,
        before.reviews[1].review.session_id
    );
    assert_eq!(
        second.review.comparison,
        before.reviews[1].review.comparison
    );
    replace(b"1");
    let back = batch(root, &["--all-jars"]);
    assert!(back.reviews.iter().all(|review| review.reused));
    assert_eq!(back.session_ids(), before.session_ids());
    assert_eq!(
        back.reviews[0].review.session_revision,
        first.review.session_revision
    );
    assert_eq!(
        fs::read_dir(root.join("home/snapshots")).unwrap().count(),
        3
    );
}

#[test]
fn abort_cancellation_and_failed_staging_before_any_review_is_saved() {
    for scenario in ["stop", "publish", "moved", "corrupt", "link"] {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let request = builds(root);
        let store = SessionStore::new(AppHome(root.join("home")));
        let error = CancellationToken::new()
            .with_scope(|cancel| {
                ReviewBatchOperation::execute_jars(
                    &store,
                    &request,
                    true,
                    &cancel,
                    |done, total, key| {
                        assert_eq!(total, 2);
                        assert_eq!(key.is_none(), done == total);
                        if scenario == "publish" && done == total {
                            cancel.request_cancel("before publication");
                        }
                        if done == 1 {
                            let file = root.join(HEAD.replace('*', "mc-2"));
                            match scenario {
                                "stop" => {
                                    cancel.request_cancel("between jars");
                                }
                                "moved" => fs::rename(&file, file.with_extension("old")).unwrap(),
                                "corrupt" => fs::write(&file, b"broken ZIP").unwrap(),
                                "link" => {
                                    let parent = file.parent().unwrap();
                                    let original = parent.with_file_name("original");
                                    fs::rename(parent, &original).unwrap();
                                    #[cfg(unix)]
                                    symlink(original, parent).unwrap();
                                    #[cfg(windows)]
                                    if let Err(error) = symlink_dir(original, parent) {
                                        // Some Windows users cannot create symbolic links. Exercise
                                        // replacement by another non-directory in that case.
                                        assert_eq!(error.raw_os_error(), Some(1314));
                                        fs::write(parent, b"not a folder").unwrap();
                                    }
                                }
                                _ => {}
                            }
                        }
                    },
                )
            })
            .unwrap_err();
        if matches!(scenario, "stop" | "publish") {
            assert!(error.as_cancellation().is_some());
        } else {
            assert!(error.to_string().contains("mc-2"));
        }
        assert_eq!(store.list_session_ids().unwrap(), []);
        assert_eq!(
            fs::read_dir(root.join("home/snapshots")).unwrap().count(),
            0
        );
    }
}
