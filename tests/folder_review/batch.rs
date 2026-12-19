use super::ok;
use super::run;
use super::source;
use std::fs;
use std::path::Path;
use teamy_cancellation::CancellationErrorExt;
use teamy_cancellation::CancellationToken;
use teamy_git::operations::ReviewBatchOperation;
use teamy_git::operations::ReviewBatchReport;
use teamy_git::operations::ReviewBatchRequest;
use teamy_git::operations::SessionCompareReport;
use teamy_git::paths::AppHome;
use teamy_git::store::SessionStore;
use tempfile::TempDir;

const BATCH: &[&str] = &["review", "batch", "--base", "base", "--head", "head"];

fn projects(root: &Path) -> ReviewBatchRequest {
    for side in ["base", "head"] {
        let data = side.as_bytes();
        source(
            root,
            side,
            &[
                ("mc-1.19.2/src/File.java", data),
                ("mc-1.21.1/src/File.java", data),
                ("mc-1.21.1/build/output", data),
                ("plain/README", data),
                (".git/src/ignore", data),
            ],
        );
    }
    source(
        root,
        "base",
        &[
            ("extra/src/one.java", b"unmatched"),
            ("plain/src/test", b"one side"),
        ],
    );
    ReviewBatchRequest {
        base: root.join("base"),
        head: root.join("head"),
        pairs: Vec::new(),
        all_sources: true,
    }
}

fn count_packs(root: &Path) -> usize {
    fs::read_dir(root.join("home/snapshots")).unwrap().count()
}

fn batch(root: &Path, args: &[&str]) -> ReviewBatchReport {
    facet_json::from_slice(&ok(root, &[BATCH, args].concat())).unwrap()
}

#[test]
fn all_sources_skips_unpaired_directories_and_reuses_only_identical_pins() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    projects(root);
    let first = batch(root, &["--all-sources"]);
    assert_eq!(first.reviews.len(), 2);
    assert_eq!(first.file_count, 2);
    assert_eq!(first.reviews[0].pair, "mc-1.19.2/src");
    assert_eq!(first.reviews[1].pair, "mc-1.21.1/src");
    assert!(first.reviews.iter().all(|review| !review.reused));
    let ids = first.session_ids();
    assert_ne!(ids[0], ids[1]);
    assert_eq!(count_packs(root), 2);
    ok(
        root,
        &[
            "session",
            "mark",
            "--session",
            ids[0].as_str(),
            "--if-revision",
            "1",
            "--status",
            "reviewed",
            "--path",
            "File.java",
        ],
    );
    ok(
        root,
        &[
            "view",
            "layout",
            "set",
            "--session",
            ids[0].as_str(),
            "--if-revision",
            "1",
            "--source-percent",
            "64",
        ],
    );
    let repeat = batch(
        root,
        &["--pair", "mc-1.21.1/src", "--pair", r"mc-1.19.2\src"],
    );
    assert_eq!(repeat.session_ids(), [ids[1].clone(), ids[0].clone()]);
    assert!(repeat.reviews.iter().all(|review| review.reused));
    assert_eq!(repeat.reviews[1].review.session_revision.value(), 2);
    assert_eq!(repeat.reviews[1].review.view_revision.value(), 2);
    assert_eq!(
        repeat.reviews[1].review.source,
        first.reviews[0].review.source
    );
    assert_eq!(count_packs(root), 2);
    let compare: SessionCompareReport = facet_json::from_slice(&ok(
        root,
        &[
            "session",
            "compare",
            "--session",
            ids[0].as_str(),
            "--session",
            ids[1].as_str(),
        ],
    ))
    .unwrap();
    assert_eq!(
        (
            compare.total_paths,
            compare.common_paths,
            compare.reviewed_changes
        ),
        (1, 1, 1)
    );
    source(root, "head", &[("mc-1.19.2/src/File.java", b"changed")]);
    let updated = batch(root, &["--all-sources"]);
    assert!(!updated.reviews[0].reused);
    assert!(updated.reviews[1].reused);
    assert_ne!(updated.session_ids()[0], ids[0]);
    assert_eq!(updated.session_ids()[1], ids[1]);
    assert_eq!(updated.reviews[0].review.session_revision.value(), 1);
    assert_eq!(count_packs(root), 3);
}

#[test]
fn exact_keys_are_validated_before_staging_even_when_the_first_key_is_real() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    projects(root);
    for flags in [
        &[][..],
        &["--pair", "mc-1.19.2/src"],
        &["--pair", "mc-1.19.2/src", "--pair", r"mc-1.19.2\src"],
        &["--pair", "mc-1.19.2/src", "--pair", "../base"],
        &["--pair", "mc-1.19.2/src", "--pair", "plain/src"],
        &["--pair", "mc-1.19.2/src", "--all-sources"],
    ] {
        let result = run(root, &[BATCH, flags].concat());
        assert!(!result.status.success(), "{flags:?}");
        assert!(!root.join("home/snapshots").exists());
        assert!(!root.join("home/sessions").exists());
    }
    let named = batch(root, &["--pair", "plain", "--pair", "mc-1.21.1"]);
    assert_eq!(named.reviews[1].review.file_count, 2);
}

#[test]
fn cancelled_or_obsolete_batch_drops_every_staged_pack_before_publication() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let request = projects(root);
    let store = SessionStore::new(AppHome(root.join("home")));
    for stop in [1, 2] {
        let error = CancellationToken::new()
            .with_scope(|cancel| {
                ReviewBatchOperation::execute(&store, &request, &cancel, |index, total, next| {
                    assert_eq!(total, 2);
                    assert_eq!(next.is_none(), index == 2);
                    if index == stop {
                        cancel.request_cancel("cancelled during batch");
                    }
                })
            })
            .unwrap_err();
        assert!(error.as_cancellation().is_some());
        assert_eq!(store.list_session_ids().unwrap(), []);
        assert_eq!(count_packs(root), 0);
    }
    let failed = CancellationToken::new()
        .with_scope(|cancel| {
            ReviewBatchOperation::execute(&store, &request, &cancel, |index, _, _| {
                if index == 1 {
                    fs::rename(
                        root.join("head/mc-1.21.1/src"),
                        root.join("head/mc-1.21.1/obsolete"),
                    )
                    .unwrap();
                }
            })
        })
        .unwrap_err();
    assert!(failed.to_string().contains("mc-1.21.1/src"));
    assert_eq!(store.list_session_ids().unwrap(), []);
    assert_eq!(count_packs(root), 0);
}

#[test]
fn even_unselected_siblings_cannot_be_a_batch_output_location() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let request = projects(root);
    let store = SessionStore::new(AppHome(root.join("head/nested/home")));
    let error = CancellationToken::new()
        .with_scope(|cancel| ReviewBatchOperation::execute(&store, &request, &cancel, |_, _, _| {}))
        .unwrap_err();
    assert!(error.to_string().contains("application home"));
    assert!(!root.join("head/nested").exists());
}
