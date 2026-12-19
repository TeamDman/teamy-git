use super::ok;
use super::run;
use super::source;
use gix::ObjectId;
use gix::hash::Kind;
use gix::open;
use gix::refs::transaction::PreviousValue;
use std::fs;
use std::path::Path;
use teamy_cancellation::CancellationToken;
use teamy_git::operations::ReviewBatchOperation;
use teamy_git::operations::ReviewBatchReport;
use teamy_git::operations::ReviewBatchRequest;
use teamy_git::operations::ReviewOpenReport;
use teamy_git::operations::ReviewPairsOperation;
use teamy_git::operations::ReviewPairsReport;
use teamy_git::operations::TagMatching;
use teamy_git::paths::AppHome;
use teamy_git::store::SessionStore;
use teamy_git_fixtures::annotated_tag;
use teamy_git_fixtures::commit;
use teamy_git_fixtures::init_with_hash;
use teamy_git_fixtures::reference;
use teamy_git_fixtures::snapshot;
use tempfile::TempDir;

const ROOTS: &[&str] = &["--base", "repo", "--head", "projection"];
const MATCH: &[&str] = &[
    "--tag-prefix",
    "v4-",
    "--folder-prefix",
    "mc-",
    "--base-prefix",
    "pkg/src",
];

fn prepare(root: &Path, hash: Kind) -> (String, String) {
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    init_with_hash(&repo, hash);
    source(
        root,
        "repo",
        &[("pkg/src/A", b"original"), ("outside", b"skip")],
    );
    let first = commit(&repo);
    annotated_tag(&repo, "v4-1.19");
    reference(&repo, "refs/tags/v4-1.20", "HEAD");
    reference(&repo, "refs/tags/v4-1.21", "HEAD");
    reference(&repo, "refs/tags/v4-extra", "HEAD");
    reference(&repo, "refs/tags/v4-feature/experiment", "HEAD");
    reference(&repo, "refs/tags/v40-1.22", "HEAD");
    source(root, "repo", &[("outside", b"other")]);
    let second = commit(&repo);
    // The tree under the chosen prefix did not change.
    reference(&repo, "refs/heads/v4-1.19", "HEAD");
    reference(&repo, "refs/heads/v4-1.22", "HEAD");
    source(root, "repo", &[("pkg/src/A", b"dirty")]);
    source(
        root,
        "projection",
        &[
            ("mc-1.19/src/A", b"after"),
            ("mc-1.19/build/task", b"ignored output"),
            ("mc-1.20/src/A", b"after"),
            ("mc-1.21/A", b"whole folder only"),
            ("mc-1.22/src/B", b"branch only"),
            ("other/src/C", b"outside folder prefix"),
        ],
    );
    (first, second)
}

fn cli(root: &Path, cmd: &str, extra: &[&str]) -> Vec<u8> {
    ok(root, &[&["review", cmd][..], ROOTS, MATCH, extra].concat())
}

#[test]
fn match_direct_local_tags_to_child_names_and_preserve_the_pins() {
    for hash in [Kind::Sha1, Kind::Sha256] {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let (first, _) = prepare(root, hash);
        let git = snapshot(&root.join("repo"));
        let files = snapshot(&root.join("projection"));
        let pairs: ReviewPairsReport = facet_json::from_slice(&cli(root, "pairs", &[])).unwrap();
        assert_eq!(pairs.pairs.len(), 3);
        assert_eq!(pairs.base_only, ["refs/tags/v4-extra"]);
        assert_eq!(pairs.head_only, ["mc-1.22"]);
        assert_eq!(pairs.pairs[2].source, None);
        let keys = pairs.batch_keys(&[], true).unwrap();
        assert_eq!(keys, ["mc-1.19/src", "mc-1.20/src"]);
        let _ = pairs.resolve("mc-1.21/src").unwrap_err();
        let pair = pairs.resolve(&keys[0]).unwrap();
        let pin = pair.base_git.unwrap();
        assert_eq!(pin.revision, "refs/tags/v4-1.19");
        assert_eq!(pin.commit.as_str(), first);
        assert_eq!(pin.prefix.unwrap().as_str(), "pkg/src");
        assert!(Path::new(&pair.base).ends_with("repo"));
        assert!(Path::new(&pair.head).ends_with("mc-1.19/src"));
        let query: ReviewPairsReport =
            facet_json::from_slice(&cli(root, "pairs", &["--query", "v4-1.20 mc-"])).unwrap();
        assert_eq!(query.pairs, [pairs.pairs[1].clone()]);
        assert!(!root.join("home/snapshots").exists());

        let single: ReviewOpenReport = facet_json::from_slice(&cli(
            root,
            "folders",
            &["--pair", r"mc-1.19\src", "--session", "single"],
        ))
        .unwrap();
        assert_eq!(single.file_count, 1);
        let batch: ReviewBatchReport =
            facet_json::from_slice(&cli(root, "batch", &["--all-sources"])).unwrap();
        assert_eq!(batch.file_count, 2);
        assert_eq!(batch.reviews.len(), 2);
        assert_eq!(
            batch.reviews[0].review.source.folders,
            single.source.folders
        );
        assert_eq!(batch.reviews[0].review.comparison, single.comparison);
        assert!(batch.reviews.iter().all(|item| !item.reused));
        let again: ReviewBatchReport = facet_json::from_slice(&cli(
            root,
            "batch",
            &["--pair", "mc-1.20/src", "--pair", "mc-1.19/src"],
        ))
        .unwrap();
        assert!(again.reviews.iter().all(|item| item.reused));
        assert_eq!(again.reviews[1].review, batch.reviews[0].review);
        assert_eq!(snapshot(&root.join("repo")), git);
        assert_eq!(snapshot(&root.join("projection")), files);
    }
}

#[test]
fn a_tag_moving_during_staging_cannot_substitute_a_different_pin_or_reuse_an_old_review() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (first, second) = prepare(root, Kind::Sha1);
    let request = ReviewBatchRequest {
        base: root.join("repo"),
        head: root.join("projection"),
        all_sources: true,
        pairs: Vec::new(),
    };
    let store = SessionStore::new(AppHome(root.join("home")));
    let strategy = TagMatching::parse(Some("refs/tags/v4-"), Some("mc-"), Some("pkg/src"))
        .unwrap()
        .unwrap();
    let pairs =
        ReviewPairsOperation::inspect(&request.base, &request.head, Some(&strategy)).unwrap();
    let checked = strategy
        .clone()
        .expect_selection(&pairs, &pairs.batch_keys(&[], true).unwrap())
        .unwrap();

    let original = CancellationToken::new()
        .with_scope(|cancel| {
            ReviewBatchOperation::execute_with_tags(
                &store,
                &request,
                Some(&checked),
                &cancel,
                |i, _, _| {
                    if i == 0 {
                        let repo = gix::open_opts(
                            &request.base,
                            open::Options::isolated().config_overrides([
                                "user.name=Fixture",
                                "user.email=test@example.invalid",
                            ]),
                        )
                        .unwrap();
                        repo.reference(
                            "refs/tags/v4-1.20",
                            ObjectId::from_hex(second.as_bytes()).unwrap(),
                            PreviousValue::MustExist,
                            "move test tag",
                        )
                        .unwrap();
                    }
                },
            )
        })
        .unwrap();
    let old = &original.reviews[1].review;
    let pin = old
        .source
        .folders
        .as_ref()
        .unwrap()
        .base_git
        .as_ref()
        .unwrap();
    assert_eq!(pin.commit.as_str(), first);
    let stale =
        ReviewPairsOperation::inspect(&request.base, &request.head, Some(&checked)).unwrap_err();
    assert!(stale.to_string().contains("changed since selection"));
    let fresh: ReviewBatchReport =
        facet_json::from_slice(&cli(root, "batch", &["--all-sources"])).unwrap();
    assert!(fresh.reviews[0].reused);
    assert!(!fresh.reviews[1].reused);
    let new = &fresh.reviews[1].review;
    assert_eq!(old.comparison, new.comparison);
    assert_ne!(old.session_id, new.session_id);
    assert_eq!(
        new.source
            .folders
            .as_ref()
            .unwrap()
            .base_git
            .as_ref()
            .unwrap()
            .commit
            .as_str(),
        second
    );
    assert_eq!(store.list_session_ids().unwrap().len(), 3);
}

#[test]
fn reject_mixed_modes_malformed_prefixes_unmatched_keys_and_missing_source_trees() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    prepare(root, Kind::Sha1);
    for (command, args) in [
        ("pairs", &["--folder-prefix", "mc-"][..]),
        ("pairs", &["--tag-prefix", "../missing"]),
        ("pairs", &["--tag-prefix", "v4-*"]),
        (
            "pairs",
            &["--tag-prefix", "v4-", "--folder-prefix", "mc-/old"],
        ),
        (
            "pairs",
            &["--tag-prefix", "v4-", "--base-prefix", "pkg/../src"],
        ),
        ("folders", &["--tag-prefix", "v4-"]),
        (
            "folders",
            &[
                "--tag-prefix",
                "v4-",
                "--base-commit",
                "HEAD",
                "--pair",
                "mc-1.20",
            ],
        ),
        (
            "folders",
            &[
                "--tag-prefix",
                "v4-",
                "--folder-prefix",
                "mc-",
                "--pair",
                "../repo",
            ],
        ),
        (
            "folders",
            &[
                "--tag-prefix",
                "v4-",
                "--folder-prefix",
                "mc-",
                "--pair",
                "mc-1.22/src",
            ],
        ),
        (
            "batch",
            &[
                "--tag-prefix",
                "v4-",
                "--folder-prefix",
                "mc-",
                "--base-prefix",
                "missing",
                "--all-sources",
            ],
        ),
    ] {
        let result = run(root, &[&["review", command][..], ROOTS, args].concat());
        assert!(!result.status.success(), "{command} {args:?}");
    }
    assert!(!root.join("home/sessions").exists());
    let dir = root.join("home/snapshots");
    if dir.exists() {
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    }
}
