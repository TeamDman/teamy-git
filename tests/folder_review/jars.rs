use super::ok;
use super::run;
use eyre::Result;
use std::fs;
use std::path::Path;
use std::process::Command;
use teamy_cancellation::CancellationToken;
use teamy_git::domain::AnchorResolutionError;
use teamy_git::domain::ByteRange;
use teamy_git::domain::ClassView;
use teamy_git::domain::DiffSide;
use teamy_git::domain::FileChangeKind;
use teamy_git::domain::JarKind;
use teamy_git::domain::MethodKind;
use teamy_git::domain::NonAnchorableReason;
use teamy_git::gui::ReviewWindowState;
use teamy_git::operations::DraftCreateOperation;
use teamy_git::operations::DraftCreateRequest;
use teamy_git::operations::FilesDiffReport;
use teamy_git::operations::FilesListReport;
use teamy_git::operations::FilesSearchReport;
use teamy_git::operations::FilesTreeReport;
use teamy_git::operations::JarStage;
use teamy_git::operations::OperationError;
use teamy_git::operations::RepoBrowseReport;
use teamy_git::operations::ReviewJarsOperation;
use teamy_git::operations::ReviewJarsRequest;
use teamy_git::operations::ReviewOpenReport;
use teamy_git::operations::SessionUpdateComparisonOperation;
use teamy_git::operations::SessionUpdateComparisonRequest;
use teamy_git::paths::AppHome;
use teamy_git::store::SessionStore;
use teamy_git_jar::fixtures::counter;
use teamy_git_jar::fixtures::jar;
use teamy_git_jar::fixtures::review_jar;
use tempfile::TempDir;
const OPEN: &[&str] = &[
    "review",
    "jars",
    "--base",
    "base.jar",
    "--head",
    "head.jar",
    "--session",
    "jars",
];

fn open(root: &Path, base: &[u8], head: &[u8]) -> Result<ReviewOpenReport> {
    fs::write(root.join("base.jar"), base)?;
    fs::write(root.join("head.jar"), head)?;
    let report = facet_json::from_slice::<ReviewOpenReport>(&ok(root, OPEN)).unwrap();
    assert_eq!(fs::read(root.join("base.jar"))?, base);
    assert_eq!(fs::read(root.join("head.jar"))?, head);
    Ok(report)
}

fn list(root: &Path) -> FilesListReport {
    facet_json::from_slice(&ok(root, &["files", "list", "--session", "jars"])).unwrap()
}

#[test]
fn jar_review_pins_class_bytes_and_resources_independently_of_the_original_paths() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    let report = open(root, &review_jar(false)?, &review_jar(true)?)?;
    let jars = report.source.jars.as_ref().unwrap();
    assert_eq!(report.file_count, 3);
    assert_eq!(jars.inventory.unchanged, 1);
    assert_eq!(jars.counts.resources, 1);
    assert_eq!(jars.counts.bytecode, 1);
    assert_eq!(jars.counts.line_numbers_only, 1);
    assert_eq!(jars.names(), ("base.jar", "head.jar"));
    let original = list(root);
    fs::write(root.join("base.jar"), b"latest scratch build")?;
    fs::write(root.join("head.jar"), b"another build")?;
    let files = list(root);
    assert_eq!(files, original);
    let kinds: Vec<_> = files
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.jar.as_ref().unwrap().kind))
        .collect();
    assert_eq!(
        kinds,
        [
            ("assets/config.json", JarKind::Resource),
            ("demo/Counter.class", JarKind::Bytecode),
            ("demo/Shifted.class", JarKind::LineNumbersOnly)
        ]
    );
    assert_eq!(files.files[2].jar.as_ref().unwrap().proven_line_cells, 3);
    assert!(files.files[0].anchorable);
    let class = &files.files[1];
    assert!(!class.anchorable && !class.base_anchorable);
    let store = SessionStore::new(AppHome(root.join("home")));
    for side in [DiffSide::Base, DiffSide::Head] {
        let draft = DraftCreateRequest {
            session_id: report.session_id.clone(),
            path: class.path.clone(),
            side,
            blob_id: class.entry().blob_id(side).cloned().unwrap(),
            byte_range: ByteRange::new(0, 1)?,
            rendered_quote: None,
            body: "comment".into(),
            expected_revision: report.session_revision,
        };
        assert_eq!(
            DraftCreateOperation::execute(&store, draft).unwrap_err(),
            OperationError::Anchor(AnchorResolutionError::NonAnchorableDocument {
                reason: NonAnchorableReason::GeneratedEvidence
            })
        );
    }
    let err = SessionUpdateComparisonOperation::execute(
        &store,
        SessionUpdateComparisonRequest {
            session_id: report.session_id,
            base: report.comparison.base,
            head: report.comparison.head,
            merge_base: None,
            expected_revision: report.session_revision,
        },
    )
    .unwrap_err();
    assert!(err.to_string().contains("review jars"));
    Ok(())
}

#[test]
fn identical_moved_entries_stay_distinct_and_no_jar_code_is_loaded() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    let a = jar(&[("a.txt", b"test"), ("opaque.class", b"not bytecode")])?;
    let b = jar(&[("b.txt", b"test"), ("opaque.class", b"still not bytecode")])?;
    let report = open(root, &a, &b)?;
    assert_eq!(report.file_count, 3);
    let files = list(root).files;
    assert_eq!(files[0].change_kind, FileChangeKind::Deleted);
    assert_eq!(files[1].change_kind, FileChangeKind::Added);
    assert_eq!(files[2].jar.as_ref().unwrap().kind, JarKind::Unclassified);
    assert!(!files[2].anchorable && !files[2].base_anchorable);
    Ok(())
}

#[test]
fn malformed_cancelled_and_conflicting_reviews_do_not_publish_snapshots() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    let store = SessionStore::new(AppHome(root.join("home")));
    let base = root.join("base.jar");
    let head = root.join("head.jar");
    fs::write(&base, review_jar(false)?)?;
    fs::write(&head, b"not a ZIP")?;
    assert!(!run(root, OPEN).status.success());
    assert_eq!(store.list_session_ids()?.len(), 0);
    let count = || fs::read_dir(root.join("home/snapshots")).unwrap().count();
    assert_eq!(count(), 0);
    let _ = CancellationToken::new()
        .with_scope(|scope| {
            scope.request_cancel("test cancel");
            ReviewJarsOperation::execute_with_scope(
                &store,
                ReviewJarsRequest {
                    pair: None,
                    base,
                    head,
                    session_id: None,
                    view_id: None,
                },
                &scope,
            )
        })
        .unwrap_err();
    assert_eq!(count(), 0);
    let bytes = review_jar(true)?;
    let report = open(root, &bytes, &bytes)?;
    assert_eq!(report.file_count, 0);
    assert_eq!(count(), 1);
    assert!(!run(root, OPEN).status.success());
    assert_eq!(count(), 1);
    assert_eq!(store.list_session_ids()?, [report.session_id]);
    Ok(())
}

fn diff(root: &Path, path: &str, extra: &[&str]) -> FilesDiffReport {
    let mut args = vec!["files", "diff", "--session", "jars", "--path", path];
    args.extend_from_slice(extra);
    facet_json::from_slice(&ok(root, &args)).unwrap()
}

#[test]
fn generated_class_rows_reuse_the_review_diff_without_exposing_comment_offsets() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    open(root, &review_jar(false)?, &review_jar(true)?)?;
    let files = list(root).files;
    let counter = "demo/Counter.class";
    let config = diff(root, "assets/config.json", &[]);
    assert_eq!(config.jar, files[0].jar);
    assert!(config.class.is_none());
    assert!(config.lines.iter().any(|line| line.head_bytes.is_some()));
    let methods = diff(
        root,
        counter,
        &[
            "--method",
            "value",
            "--descriptor",
            "(I)I",
            "--split",
            "--context",
            "0",
        ],
    );
    assert_eq!(methods.jar, files[1].jar);
    let info = methods.class.unwrap();
    assert_eq!(info.methods.len(), 1);
    assert_eq!(info.methods[0].kind, MethodKind::Bytecode);
    assert_eq!(info.methods[0].descriptor, "(I)I");
    assert_eq!(info.head.unwrap().methods, 3);
    assert_eq!(
        methods.non_anchorable_reason,
        Some(NonAnchorableReason::GeneratedEvidence)
    );
    assert_eq!(methods.lines.len(), 2);
    assert!(methods.lines[0].text.contains("iconst_1"));
    assert!(methods.lines[1].text.contains("iconst_2"));
    assert!(
        methods
            .lines
            .iter()
            .all(|l| l.head_bytes.is_none() && l.base_bytes.is_none())
    );
    assert!(methods.split_rows.is_some());
    let raw = diff(root, counter, &["--class-view", "raw"]);
    assert_eq!(raw.jar, files[1].jar);
    assert_eq!(raw.class.unwrap().selection.view, ClassView::Raw);
    assert_eq!(raw.base_blob_id, methods.base_blob_id);
    assert_eq!(raw.head_blob_id, methods.head_blob_id);
    assert!(raw.lines.iter().any(|l| l.text.contains("1a 05 60 ac")));
    let shift = diff(root, "demo/Shifted.class", &[]);
    assert_eq!(shift.jar, files[2].jar);
    assert_eq!(shift.lines.iter().filter(|l| l.is_change()).count(), 6);
    for subset in [
        &["--path", counter, "--method", "value"][..],
        &["--path", counter, "--descriptor", "(I)I"],
        &[
            "--path",
            counter,
            "--method",
            "value",
            "--descriptor",
            "()I",
        ],
        &[
            "--path",
            counter,
            "--class-view",
            "raw",
            "--method",
            "value",
            "--descriptor",
            "(I)I",
        ],
        &["--path", "assets/config.json", "--class-view", "bytecode"],
    ] {
        let mut args = vec!["files", "diff", "--session", "jars"];
        args.extend_from_slice(subset);
        assert!(!run(root, &args).status.success(), "{args:?}");
    }
    Ok(())
}

#[test]
fn zip_comments_are_a_separate_read_only_diff() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    let base = review_jar(false)?;
    let mut head = base.clone();
    let n = head.len();
    head[n - 2..].copy_from_slice(&4u16.to_le_bytes());
    head.extend(b"note");
    let report = open(root, &base, &head)?;
    assert_eq!(report.file_count, 1);
    let file = list(root).files.pop().unwrap();
    assert_eq!(file.jar.as_ref().unwrap().kind, JarKind::ArchiveMetadata);
    assert!(!file.anchorable && !file.base_anchorable);
    let doc = diff(root, file.path.as_str(), &[]);
    assert_eq!(doc.jar, file.jar);
    assert!(
        doc.lines
            .iter()
            .any(|l| l.text.contains("Archive comment · 4 bytes"))
    );
    assert!(
        doc.lines
            .iter()
            .all(|l| l.head_bytes.is_none() && l.base_bytes.is_none())
    );
    Ok(())
}

#[test]
fn filter_and_tree_preserve_the_primary_jar_category_in_both_readers() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    let report = open(root, &review_jar(false)?, &review_jar(true)?)?;
    let store = SessionStore::new(AppHome(root.join("home")));
    let window = ReviewWindowState::load(store, report.session_id, report.view_id)?;
    let initial = window.document.as_ref().unwrap();
    assert_eq!(initial.path.as_str(), "demo/Counter.class");
    assert_eq!(initial.jar, window.files[1].jar);
    assert_eq!(
        initial.class.as_ref().unwrap().methods[0].descriptor,
        "(I)I"
    );
    assert_eq!(window.view.diff.context, Some(5));
    for (name, index) in [("resource", 0), ("bytecode", 1), ("line-numbers-only", 2)] {
        let list: FilesListReport = facet_json::from_slice(&ok(
            root,
            &["files", "list", "--session", "jars", "--jar-kind", name],
        ))
        .unwrap();
        assert_eq!(
            list.jar_counts.as_ref(),
            Some(&report.source.jars.as_ref().unwrap().counts)
        );
        assert_eq!(list.files.len(), 1);
        assert_eq!(list.files[0], window.files[index]);
        let tree: FilesTreeReport = facet_json::from_slice(&ok(
            root,
            &["files", "tree", "--session", "jars", "--jar-kind", name],
        ))
        .unwrap();
        assert_eq!(tree.file_count, 1);
        let row = tree.rows.iter().find(|r| !r.is_folder()).unwrap();
        assert_eq!(row.jar.as_deref(), window.files[index].jar.as_ref());
    }
    let search: FilesSearchReport = facet_json::from_slice(&ok(
        root,
        &[
            "files",
            "search",
            "--session",
            "jars",
            "--text",
            "offset",
            "--jar-kind",
            "resource",
        ],
    ))
    .unwrap();
    assert_eq!(search.matching_files, 1);
    assert_eq!(search.files_with_matches, 1);
    Ok(())
}

#[test]
fn jar_browser_lists_files_without_parsing_them_or_choosing_subdirectories() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    for name in ["Zulu.jar", "demo.JAR", "not.jar.txt", "demo.zip"] {
        fs::write(root.join(name), b"Not a ZIP")?;
    }
    fs::create_dir(root.join("also.jar"))?;
    fs::create_dir(root.join(".git"))?;
    let browse = |args: &[&str]| -> RepoBrowseReport {
        facet_json::from_slice(&ok(root, &[&["repo", "browse"][..], args].concat())).unwrap()
    };
    let plain = browse(&[]);
    assert!(plain.jars.is_none());
    assert!(plain.git_marker);
    assert!(plain.folders.iter().any(|entry| entry.name == "also.jar"));
    assert!(!plain.folders.iter().any(|entry| entry.name == ".git"));
    let report = browse(&["--jars", "--path", "demo.JAR"]);
    assert_eq!(report.folders, plain.folders);
    assert_eq!(report.jars.unwrap(), ["demo.JAR", "Zulu.jar"]);
    fs::write(root.join("sfm_forge-1.21-4.34.jar"), b"Not a ZIP")?;
    fs::create_dir(root.join("sfm-forge-1.21-dev"))?;
    let matched = browse(&["--jars", "--query", "1.21 SFM-FORGE"]);
    assert_eq!(matched.jars.unwrap(), ["sfm_forge-1.21-4.34.jar"]);
    assert_eq!(matched.folders.len(), 1);
    assert_eq!(matched.folders[0].name, "sfm-forge-1.21-dev");
    let empty = browse(&["--jars", "--query", "zulu demo"]);
    assert_eq!(empty.folders, []);
    assert_eq!(empty.jars, Some(Vec::new()));
    assert_eq!(
        browse(&["--jars", "--path", "also.jar"]).jars,
        Some(Vec::new())
    );
    Ok(())
}

#[test]
fn cancellation_at_each_jar_checkpoint_leaves_no_saved_review_or_private_pack() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    let store = SessionStore::new(AppHome(root.join("home")));
    let base = root.join("base.jar");
    let head = root.join("head.jar");
    fs::write(&base, review_jar(false)?)?;
    fs::write(&head, review_jar(true)?)?;
    let request = ReviewJarsRequest {
        pair: None,
        base,
        head,
        session_id: None,
        view_id: None,
    };
    let steps = [
        JarStage::Base,
        JarStage::Head,
        JarStage::Entries,
        JarStage::Snapshot,
        JarStage::Publishing,
    ];
    for (index, stage) in steps.iter().enumerate() {
        let mut seen = Vec::new();
        let result = CancellationToken::new().with_scope(|scope| {
            ReviewJarsOperation::execute_with_progress(&store, request.clone(), &scope, |step| {
                seen.push(step);
                if &step == stage {
                    scope.request_cancel("Stop comparison");
                }
            })
        });
        let _error = result.unwrap_err();
        assert_eq!(seen, steps[..=index]);
        assert_eq!(store.list_session_ids()?.len(), 0);
        if let Ok(entries) = fs::read_dir(root.join("home/snapshots")) {
            assert_eq!(entries.count(), 0);
        }
    }
    Ok(())
}

#[test]
fn source_mode_is_opt_in_and_checks_the_method_before_launching_java() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    open(root, &review_jar(false)?, &review_jar(true)?)?;
    let invoke = |extra: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_teamy-git"))
            .current_dir(root)
            .env("TEAMY_GIT_HOME", root.join("home"))
            .env("TEAMY_GIT_CACHE", root.join("cache"))
            .env_remove("TEAMY_GIT_VINEFLOWER")
            .args([
                "files",
                "diff",
                "--session",
                "jars",
                "--path",
                "demo/Counter.class",
                "--class-view",
                "source",
            ])
            .args(extra)
            .output()
            .unwrap();
        assert!(!output.status.success());
        String::from_utf8_lossy(&output.stderr).into_owned()
    };
    assert!(invoke(&[]).contains("TEAMY_GIT_VINEFLOWER"));
    assert!(invoke(&["--method", "value", "--descriptor", "()I"]).contains("No changed method"));
    let listing = diff(root, "demo/Counter.class", &[]);
    let class = listing.class.unwrap();
    assert_eq!(class.selection.view, ClassView::Bytecode);
    assert!(class.source.is_none());
    Ok(())
}

#[test]
#[ignore = "requires explicitly configured local Vineflower 1.12.0 and Java 17+"]
fn java_source_is_derived_from_pins_and_keeps_raw_evidence() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    open(root, &review_jar(false)?, &review_jar(true)?)?;
    fs::write(root.join("base.jar"), b"modified after open")?;
    fs::write(root.join("head.jar"), b"modified after open")?;
    let path = "demo/Counter.class";
    let listing = diff(root, path, &[]);
    let java = diff(
        root,
        path,
        &[
            "--class-view",
            "source",
            "--method",
            "value",
            "--descriptor",
            "(I)I",
            "--syntax",
            "--split",
        ],
    );
    assert_eq!(listing.jar, java.jar);
    assert_eq!(listing.base_blob_id, java.base_blob_id);
    assert_eq!(listing.head_blob_id, java.head_blob_id);
    assert_eq!(
        java.non_anchorable_reason,
        Some(NonAnchorableReason::GeneratedEvidence)
    );
    assert!(
        java.lines
            .iter()
            .all(|line| line.head_bytes.is_none() && line.base_bytes.is_none())
    );
    assert_eq!(java.lines.iter().filter(|line| line.is_change()).count(), 2);
    assert!(java.lines.iter().any(|line| !line.syntax.is_empty()));
    assert!(
        java.lines
            .iter()
            .any(|line| line.text.contains("return var0 + 1"))
    );
    assert!(
        java.lines
            .iter()
            .any(|line| line.text.contains("return var0 + 2"))
    );
    assert!(
        java.lines
            .iter()
            .all(|line| !line.text.contains("42") && !line.text.contains("Tokens:"))
    );
    let class = java.class.unwrap();
    assert_eq!(class.java_methods.len(), 1);
    assert_eq!(class.java_methods[0].head.unwrap().start_line, 4);
    assert_eq!(class.java_methods[0].head.unwrap().end_line, 6);
    let status = class.source.unwrap();
    assert!(status.method_focused && !status.identical_text && status.fallback.is_none());
    let info = status.provenance;
    assert_eq!(info.version, "1.12.0");
    assert_ne!(
        info.base.unwrap().class_sha256,
        info.head.unwrap().class_sha256
    );
    let line = diff(
        root,
        "demo/Shifted.class",
        &[
            "--class-view",
            "source",
            "--method",
            "<init>",
            "--descriptor",
            "()V",
        ],
    );
    let source = line.class.unwrap().source.unwrap();
    assert!(!source.method_focused && source.fallback.is_some());
    assert!(source.identical_text);
    assert_eq!(line.jar.unwrap().kind, JarKind::LineNumbersOnly);
    assert!(line.lines.iter().all(|l| !l.is_change()));
    assert!(line.lines.iter().any(|l| l.text.contains("class Shifted")));
    Ok(())
}

fn search_entries(root: &Path, args: &[&str]) -> FilesSearchReport {
    facet_json::from_slice(&ok(
        root,
        &[&["files", "search", "--session", "jars"][..], args].concat(),
    ))
    .unwrap()
}

#[test]
fn search_uses_listing_line_numbers_and_never_blob_offsets_for_bytecode() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    open(root, &review_jar(false)?, &review_jar(true)?)?;
    fs::write(root.join("base.jar"), b"replaced after pinning")?;
    fs::write(root.join("head.jar"), b"unrelated new build")?;
    let list = diff(root, "demo/Counter.class", &[]);
    let results = search_entries(
        root,
        &[
            "--text",
            "iconst_",
            "--jar-kind",
            "bytecode",
            "--changes-only",
        ],
    );
    assert_eq!(results.matching_files, 1);
    assert_eq!(results.files_searched, 1);
    assert_eq!(results.match_count, 2);
    assert_eq!(results.truncated_listings, 0);
    for (hit, line) in results
        .matches
        .iter()
        .zip(list.lines.iter().filter(|line| line.is_change()))
    {
        assert_eq!(hit.path, list.path);
        assert_eq!(
            (hit.head_line, hit.base_line),
            (line.head_line, line.base_line)
        );
        assert_eq!(hit.listing, Some(JarKind::Bytecode));
        assert!(hit.head_bytes.is_none() && hit.base_bytes.is_none());
        assert_eq!(
            &line.text[hit.line_bytes.start..hit.line_bytes.end],
            "iconst_"
        );
    }
    let head = search_entries(
        root,
        &[
            "--text",
            "iconst_",
            "--jar-kind",
            "bytecode",
            "--side",
            "head",
        ],
    );
    assert_eq!(head.matches.len(), 1);
    assert_eq!(head.matches[0].head_line, results.matches[1].head_line);
    let second = search_entries(
        root,
        &[
            "--text",
            "iconst_",
            "--jar-kind",
            "bytecode",
            "--offset",
            "1",
            "--limit",
            "1",
        ],
    );
    assert_eq!(second.matches, results.matches[1..]);
    let all = search_entries(root, &["--text", "LineNumberTable"]);
    assert_eq!(all.matching_files, 3);
    assert_eq!(all.files_searched, 3);
    assert_eq!(all.files_with_matches, 2);
    let resource = search_entries(root, &["--text", "offset", "--side", "base"]);
    assert!(resource.matches[0].base_bytes.is_some());
    assert!(resource.matches[0].listing.is_none());
    let none = search_entries(root, &["--text", "value", "--content", "equivalent"]);
    assert_eq!(none.matching_files, 0);
    Ok(())
}

#[test]
fn zip_metadata_search_targets_the_generated_report() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    let a = jar(&[("one", b"foo"), ("two", b"bar")])?;
    let b = jar(&[("two", b"bar"), ("one", b"foo")])?;
    let review = open(root, &a, &b)?;
    let path = review.source.jars.unwrap().inventory.metadata_path.unwrap();
    let result = search_entries(
        root,
        &["--text", "Local order", "--jar-kind", "archive-metadata"],
    );
    assert_eq!(result.files_searched, 1);
    assert_eq!(result.match_count, 2);
    for hit in result.matches {
        assert_eq!(hit.path.as_str(), path);
        assert_eq!(hit.listing, Some(JarKind::ArchiveMetadata));
        assert!(hit.base_bytes.is_none() && hit.head_bytes.is_none());
    }
    Ok(())
}

#[test]
fn class_filters_keep_malformed_additions_and_removals_unclassified() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    let a = jar(&[("old.class", &counter(false)), ("bad-old.class", b"?")])?;
    let b = jar(&[("new.class", &counter(true)), ("bad-new.class", b"!")])?;
    open(root, &a, &b)?;
    for (category, expected) in [
        ("unclassified", 2),
        ("class-added", 1),
        ("class-removed", 1),
        ("signature", 0),
        ("bytecode", 0),
        ("line-numbers-only", 0),
    ] {
        let result = search_entries(root, &["--text", "class", "--jar-kind", category]);
        assert_eq!(result.files_searched, expected, "{category}");
        assert_eq!(result.files_with_matches, expected, "{category}");
        assert_eq!(result.matching_files, expected, "{category}");
    }
    Ok(())
}
