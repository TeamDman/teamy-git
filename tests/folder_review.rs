#[path = "folder_review/batch.rs"]
mod batch;
#[path = "folder_review/browse.rs"]
mod browse;
#[path = "folder_review/content.rs"]
mod content;
#[path = "folder_review/definitions.rs"]
mod definitions;
#[path = "folder_review/eol.rs"]
mod eol;
#[path = "folder_review/git_base.rs"]
mod git_base;
#[path = "folder_review/jar_pairs.rs"]
mod jar_pairs;
#[path = "folder_review/jars.rs"]
mod jars;
#[path = "folder_review/links.rs"]
mod links;
#[path = "folder_review/methods.rs"]
mod methods;
#[path = "folder_review/tag_matching.rs"]
mod tag_matching;
#[path = "folder_review/variants.rs"]
mod variants;
use std::process::Output;
#[path = "folder_review/compare.rs"]
mod compare;
#[path = "folder_review/split.rs"]
mod split;
use std::fs;
use std::path::Path;
use std::process::Command;
use teamy_git::document::DocumentContentState;
use teamy_git::domain::AnchorResolutionError;
use teamy_git::domain::ByteRange;
use teamy_git::domain::DiffSide;
use teamy_git::domain::FileChangeKind;
use teamy_git::domain::LineEnding;
use teamy_git::domain::NonAnchorableReason;
use teamy_git::domain::RepoRelativePath;
use teamy_git::domain::Revision;
use teamy_git::domain::SourceTarget;
use teamy_git::domain::SyntaxKind;
use teamy_git::gui::ReviewWindowState;
use teamy_git::operations::*;
use teamy_git::paths::AppHome;
use teamy_git::store::SessionStore;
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

fn source(root: &Path, dir: &str, files: &[(&str, &[u8])]) {
    for (name, content) in files {
        let path = root.join(dir).join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
}

fn open_pair(root: &Path, store: &SessionStore) -> ReviewOpenReport {
    let out = Command::new(env!("CARGO_BIN_EXE_teamy-git"))
        .current_dir(root)
        .env("TEAMY_GIT_HOME", store.app_home().as_os_str())
        .env("TEAMY_GIT_CACHE", root.join("cache"))
        .args([
            "--output-format",
            "json",
            "review",
            "folders",
            "--base",
            "base",
            "--head",
            "head",
            "--session",
            "comparison",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    facet_json::from_slice::<ReviewOpenReport>(&out.stdout).unwrap()
}

#[test]
fn gametest_reports_working_tree_warning_and_missing_sfm_cli_cleanly() {
    use teamy_git_review::test_run::ReviewedTestFile;
    use teamy_git_review::test_run::TestDiscovery;
    use teamy_git_review::test_run::TestPlan;
    use teamy_git_review::test_run::WORKING_TREE_DIFFERS_WARNING;

    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let store = SessionStore::new(AppHome(root.join("home")));
    let project = "platform/minecraft/projections/sfm-4.35.0/mc-26.1.2";
    let java = format!("{project}/src/gametest/java/example/Sample.java");
    source(root, "base", &[(&java, b"class Before {}")]);
    source(root,"head",&[
        (&java,b"class Reviewed {}"),
        ("platform/minecraft/projections.json",br#"{"schema_version":1,"projections":{"sfm-4.35.0/mc-26.1.2":{"minecraft_version":"26.1.2","mod_version":"4.35.0"}}}"#),
        (&format!("{project}/gradle.properties"),b"minecraft_version=26.1.2\nmod_version=4.35.0\n"),
        (&format!("{project}/sfm-toolchain.lock.json"),b"{}")
    ]);
    let opened = open_pair(root, &store);
    let path = RepoRelativePath::parse(java.as_str()).unwrap();
    let reviewed = ReviewedTestFile::load(&store, &opened.session_id, &path, None).unwrap();
    assert_eq!(reviewed.bytes, b"class Reviewed {}");
    let mut previous = reviewed.revision.clone();
    previous.path = RepoRelativePath::parse("another/file.java").unwrap();
    assert!(
        ReviewedTestFile::load(&store, &opened.session_id, &path, Some(&previous))
            .unwrap_err()
            .to_string()
            .contains("displayed review changed")
    );
    source(root, "head", &[(&java, b"class Edited {}")]);
    let args = ["--session", "comparison", "--path", java.as_str()];
    let ids = ["--filter", "sfm:example"];

    let run_without_sfm = |cli_args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_teamy-git"))
            .current_dir(root)
            .env("TEAMY_GIT_HOME", root.join("home"))
            .env("TEAMY_GIT_CACHE", root.join("cache"))
            .env("PATH", "")
            .args(["--output-format", "json"])
            .args(cli_args)
            .output()
            .unwrap()
    };

    let discovery_out = run_without_sfm(&[&["gametest", "discover"][..], &args].concat());
    assert!(
        discovery_out.status.success(),
        "{}",
        String::from_utf8_lossy(&discovery_out.stderr)
    );
    let status: TestDiscovery = facet_json::from_slice(&discovery_out.stdout).unwrap();
    assert!(status.working_tree_differs);
    assert_ne!(status.reviewed_sha256, status.working_sha256);
    assert!(!status.repo_root.starts_with(r"\\?\"));
    assert!(!status.project_root.starts_with(r"\\?\"));
    assert!(
        status
            .warnings
            .iter()
            .any(|warning| warning == WORKING_TREE_DIFFERS_WARNING)
    );
    assert!(status.sfm_executable.is_none());
    assert!(
        status
            .blocked_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("PATH"))
    );

    let plan_out = run_without_sfm(&[&["gametest", "plan"][..], &args, &ids].concat());
    assert!(
        plan_out.status.success(),
        "{}",
        String::from_utf8_lossy(&plan_out.stderr)
    );
    let plan: TestPlan = facet_json::from_slice(&plan_out.stdout).unwrap();
    assert!(!plan.can_run);
    assert!(plan.next_step.contains("PATH"));
    assert_eq!(plan.filter.as_deref(), Some("sfm:example"));

    let invalid_keep_open = run_without_sfm(
        &[
            &["gametest", "plan"][..],
            &args,
            &ids,
            &["--mode", "server", "--keep-open"],
        ]
        .concat(),
    );
    assert!(!invalid_keep_open.status.success());
    assert!(String::from_utf8_lossy(&invalid_keep_open.stderr).contains("--keep-open"));

    let result = run_without_sfm(&[&["gametest", "run"][..], &args, &ids].concat());
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("PATH"));
    assert_eq!(
        fs::read(root.join("head").join(java)).unwrap(),
        b"class Edited {}"
    );
}

#[test]
fn folder_location_uses_the_changed_side_and_reports_missing_live_files() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let store = SessionStore::new(AppHome(root.join("home")));
    source(root, "base", &[("removed.txt", b"old")]);
    source(root, "head", &[("nested/new.txt", b"new")]);
    open_pair(root, &store);
    let resolve = |path| {
        facet_json::from_slice::<ReviewFilePath>(&ok(
            root,
            &["files", "path", "--session", "comparison", "--path", path],
        ))
        .unwrap()
    };
    let added = resolve("nested/new.txt");
    assert_eq!(added.side, DiffSide::Head);
    assert_eq!(fs::read(added.absolute_path.unwrap()).unwrap(), b"new");
    let old = resolve("removed.txt");
    assert_eq!(old.side, DiffSide::Base);
    assert_eq!(fs::read(old.absolute_path.unwrap()).unwrap(), b"old");
    fs::rename(root.join("base"), root.join("archived")).unwrap();
    let old = resolve("removed.txt");
    assert!(old.absolute_path.is_none());
    assert_eq!(old.relative_path.as_str(), "removed.txt");
}

#[test]
fn content_zoom_cli_uses_user_preferences_without_a_session_or_window() {
    use teamy_git_review::content_zoom::ContentZoom;
    use teamy_git_review::content_zoom::DEFAULT_FONT_SIZE;
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let prefs = |args: &[&str]| facet_json::from_slice::<ContentZoom>(&ok(root, args)).unwrap();
    assert_eq!(prefs(&["zoom", "get"]).font_size, DEFAULT_FONT_SIZE);
    assert_eq!(prefs(&["zoom", "set", "--size", "23"]).font_size, 23);
    assert_eq!(prefs(&["zoom", "out"]).font_size, 22);
    assert_eq!(prefs(&["zoom", "in"]).font_size, 23);
    assert_eq!(prefs(&["zoom", "get"]).font_size, 23);
    assert_eq!(prefs(&["zoom", "reset"]).font_size, DEFAULT_FONT_SIZE);
    assert!(!root.join("home/sessions").exists());
}

#[test]
fn folders_pin_only_changes_and_preserve_anchors_after_regeneration() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let store = SessionStore::new(AppHome(root.join("home")));
    source(
        root,
        "base",
        &[
            ("src/test.java", b"old\r\n"),
            ("same", b"ignored"),
            ("removed", b"previous\nmore\n"),
            ("orig", b"moved\n"),
            (".git/config", b"old"),
        ],
    );
    source(
        root,
        "head",
        &[
            ("src/test.java", b"new\r\n"),
            ("same", b"ignored"),
            ("image", &[0, 42]),
            ("renamed", b"moved\n"),
            (".git/config", b"new"),
        ],
    );
    let report = open_pair(root, &store);
    assert_eq!(report.file_count, 4);
    let pair = report.source.folders.unwrap();
    assert_eq!(
        Path::new(&pair.base),
        root.join("base").canonicalize().unwrap()
    );
    assert_eq!(
        Path::new(&pair.head),
        root.join("head").canonicalize().unwrap()
    );
    assert!(
        Path::new(&report.source.repo_path).starts_with(store.app_home().canonicalize().unwrap())
    );
    assert_eq!(fs::read(root.join("base/.git/config")).unwrap(), b"old");
    assert_eq!(
        fs::read(root.join("head/src/test.java")).unwrap(),
        b"new\r\n"
    );
    assert!(!root.join("head/.git/index").exists());
    fs::rename(root.join("base"), root.join("archived")).unwrap();
    fs::write(root.join("head/src/test.java"), b"regenerated").unwrap();
    let files = FilesListOperation::execute(
        &store,
        FilesListRequest {
            session_id: report.session_id.clone(),
        },
    )
    .unwrap()
    .files;
    assert_eq!(files.len(), 4);
    assert_eq!(
        files[0].non_anchorable_reason,
        Some(NonAnchorableReason::BinaryContent)
    );
    assert_eq!(files[1].change_kind, FileChangeKind::Deleted);
    assert_eq!(files[1].deletion_count, 1);
    assert_eq!(files[1].deleted_line_count, 2);
    assert_eq!(files[2].old_path.as_ref().unwrap().as_str(), "orig");
    assert_eq!(files[3].added_line_count, 1);
    let draft = DraftCreateOperation::execute(
        &store,
        DraftCreateRequest {
            session_id: report.session_id.clone(),
            path: RepoRelativePath::parse("src/test.java").unwrap(),
            side: DiffSide::Head,
            blob_id: files[3].head_blob_id.clone().unwrap(),
            byte_range: ByteRange::new(0, 3).unwrap(),
            rendered_quote: None,
            body: "note".into(),
            expected_revision: Revision::INITIAL,
        },
    )
    .unwrap();
    let detail = DraftGetOperation::execute(
        &store,
        DraftGetRequest {
            session_id: report.session_id,
            draft_id: draft.draft.draft_id,
        },
    )
    .unwrap();
    assert_eq!(detail.anchor.raw_source_slice, "new");
    check_base_drafts(&store, &detail, &files);
}

fn check_base_drafts(store: &SessionStore, detail: &DraftDetail, files: &[ChangedFileReport]) {
    for (index, expected) in [(1, "previous"), (2, "moved"), (3, "old")] {
        let file = &files[index];
        let base = DraftCreateOperation::execute(
            store,
            DraftCreateRequest {
                session_id: detail.session_id.clone(),
                path: file.path.clone(),
                side: DiffSide::Base,
                blob_id: file.base_blob_id.clone().unwrap(),
                byte_range: ByteRange::new(0, expected.len()).unwrap(),
                rendered_quote: None,
                body: "note on original".into(),
                expected_revision: store.load_session(&detail.session_id).unwrap().revision,
            },
        )
        .unwrap();
        let base = DraftGetOperation::execute(
            store,
            DraftGetRequest {
                session_id: detail.session_id.clone(),
                draft_id: base.draft.draft_id,
            },
        )
        .unwrap();
        assert_eq!(base.anchor.side, DiffSide::Base);
        assert_eq!(base.anchor.old_path, file.old_path);
        assert_eq!(base.anchor.raw_source_slice, expected);
    }
}

#[test]
fn identical_inputs_and_failed_session_creation_leave_one_snapshot() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let store = SessionStore::new(AppHome(root.join("home")));
    source(root, "src", &[("unchanged", b"identical")]);
    let request = ReviewFoldersRequest {
        base: root.join("src"),
        head: root.join("src"),
        session_id: None,
        view_id: None,
    };
    let first = ReviewFoldersOperation::execute(&store, request.clone()).unwrap();
    assert_eq!(first.file_count, 0);
    let duplicate = ReviewFoldersRequest {
        session_id: Some(first.session_id),
        ..request
    };
    let _ = ReviewFoldersOperation::execute(&store, duplicate).unwrap_err();
    assert_eq!(
        fs::read_dir(store.app_home().join("snapshots"))
            .unwrap()
            .count(),
        1
    );
}

#[test]
fn rejects_an_app_home_inside_the_compared_folder_before_creating_it() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let store = SessionStore::new(AppHome(root.join("nested/home")));
    let request = ReviewFoldersRequest {
        base: root.into(),
        head: root.into(),
        session_id: None,
        view_id: None,
    };
    let error = ReviewFoldersOperation::execute(&store, request).unwrap_err();
    assert!(error.to_string().contains("application home"));
    assert!(!root.join("nested").exists());
}

#[test]
fn syntax_comes_from_separate_whole_files_before_context_filtering() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let store = SessionStore::new(AppHome(root.join("home")));
    source(root, "base", &[("Demo.java", b"/*\r\nremoved\r\n*/\n")]);
    source(
        root,
        "head",
        &[("Demo.java", b"/*\r\n*/ public class Demo {}\n")],
    );
    open_pair(root, &store);
    let out = Command::new(env!("CARGO_BIN_EXE_teamy-git"))
        .current_dir(root)
        .env("TEAMY_GIT_HOME", store.app_home().as_os_str())
        .env("TEAMY_GIT_CACHE", root.join("cache"))
        .args([
            "--output-format",
            "json",
            "files",
            "diff",
            "--session",
            "comparison",
            "--path",
            "Demo.java",
            "--context",
            "0",
            "--syntax",
            "--inline",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report = facet_json::from_slice::<FilesDiffReport>(&out.stdout).unwrap();
    assert_eq!(report.lines.len(), 3);
    assert_eq!(report.lines[0].text, "removed");
    assert_eq!(report.lines[0].syntax[0].kind, SyntaxKind::Comment);
    let added = &report.lines[2];
    assert_eq!(added.head_line, Some(2));
    let edits = added.inline.as_ref().unwrap();
    assert_eq!(edits.counterpart_line, 3);
    assert_eq!(
        edits.ranges[0].slice_utf8(&added.text).unwrap(),
        " public class Demo {}"
    );
    assert!(!edits.ending_changed);
    assert_eq!(report.lines[1].inline.as_ref().unwrap().counterpart_line, 2);
    assert_eq!(report.lines[0].inline, None);
    let keyword = added
        .syntax
        .iter()
        .find(|span| span.kind == SyntaxKind::Keyword)
        .unwrap();
    assert_eq!(keyword.bytes.slice_utf8(&added.text).unwrap(), "public");
}

#[test]
fn source_rows_reconstruct_each_blob_with_independent_byte_ranges() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let store = SessionStore::new(AppHome(root.join("home")));
    let before = "first\r\nold\n\nsame\nlast\n";
    let after = "first\r\nnew 🦀\r\n\nsame\nlast";
    source(
        root,
        "base",
        &[
            ("file", before.as_bytes()),
            ("gone", b"bye\nnow\n"),
            ("binary", &[0, 1]),
            ("mixed", b"\xff\n"),
        ],
    );
    source(
        root,
        "head",
        &[
            ("file", after.as_bytes()),
            ("binary", &[0, 2]),
            ("mixed", b"text\n"),
        ],
    );
    let report = open_pair(root, &store);
    let diff = |name: &str, context: Option<usize>| {
        FilesDiffOperation::execute(
            &store,
            report.session_id.clone(),
            &RepoRelativePath::parse(name).unwrap(),
            context,
            false,
        )
        .unwrap()
    };
    let full = diff("file", None);
    assert_eq!(full.lines.len(), 7);
    assert!(full.lines.iter().all(|line| line.inline.is_none()));
    check_jump(&store, &report);
    let mut old = String::new();
    let mut new = String::new();
    for line in &full.lines {
        let end = match line.ending {
            LineEnding::Lf => "\n",
            LineEnding::Crlf => "\r\n",
            LineEnding::Missing => "",
        };
        if line.base_line.is_some() {
            old.push_str(&line.text);
            old.push_str(end);
        }
        if line.head_line.is_some() {
            new.push_str(&line.text);
            new.push_str(end);
        }
        assert_eq!(
            line.base_bytes.is_some(),
            line.base_line.is_some() && !line.text.is_empty()
        );
        if let Some(bytes) = line.base_bytes {
            assert_eq!(bytes.slice_utf8(before).unwrap(), line.text);
        }
        if let Some(bytes) = line.head_bytes {
            assert_eq!(bytes.slice_utf8(after).unwrap(), line.text);
            assert!(line.head_line.is_some());
        }
    }
    assert_eq!(old, before);
    assert_eq!(new, after);
    let changes = diff("file", Some(0));
    assert_eq!(changes.lines.len(), 4);
    assert_eq!(changes.lines[0].head_bytes, None);
    assert_eq!(changes.lines[1].head_line, Some(2));
    assert_eq!(changes.lines[1].ending, LineEnding::Crlf);
    assert_eq!(changes.lines[3].ending, LineEnding::Missing);
    assert_eq!(diff("file", Some(1)).lines, full.lines);
    assert_eq!(diff("file", Some(usize::MAX)).lines, full.lines);
    let deleted = diff("gone", None);
    assert_eq!(
        deleted.non_anchorable_reason,
        Some(NonAnchorableReason::DeletedOnHead)
    );
    assert_eq!(deleted.lines.len(), 2);
    assert!(deleted.lines.iter().all(|row| row.head_bytes.is_none()
        && row.head_line.is_none()
        && row.base_bytes.is_some()));
    let binary = diff("binary", None);
    assert_eq!(binary.lines, []);
    assert_eq!(
        binary.non_anchorable_reason,
        Some(NonAnchorableReason::BinaryContent)
    );
    assert!(diff("mixed", None).base_text_unavailable);
}

fn check_jump(store: &SessionStore, report: &ReviewOpenReport) {
    let mut state = ReviewWindowState::load(
        store.clone(),
        report.session_id.clone(),
        report.view_id.clone(),
    )
    .unwrap();
    state
        .select_file(RepoRelativePath::parse("file").unwrap(), None)
        .unwrap();
    let doc = state.document.as_ref().unwrap();
    let DocumentContentState::Anchorable { blocks, .. } = &doc.state else {
        panic!("plain source is anchorable")
    };
    assert!(
        blocks.is_empty(),
        "duplicate text mapping for a source diff"
    );
    let anchor = |block, chars| {
        doc.build_anchor(
            state.session.source.clone(),
            state.session.comparison.clone(),
            block,
            chars,
        )
    };
    let crab = anchor(1, 4..5).unwrap();
    assert_eq!(crab.raw_source_slice, "🦀");
    assert_eq!(crab.byte_range, ByteRange::new(11, 15).unwrap());
    assert_eq!(
        anchor(2, 0..0).unwrap_err(),
        AnchorResolutionError::EmptySelection
    );
    assert!(matches!(
        anchor(1, 4..6),
        Err(AnchorResolutionError::OutOfBounds {
            available_chars: 5,
            ..
        })
    ));
    assert!(matches!(
        anchor(5, 0..1),
        Err(AnchorResolutionError::OutOfBounds {
            available_chars: 0,
            ..
        })
    ));
    let diff = doc.source_diff.as_ref().unwrap();
    assert_eq!(diff.changes, [1, 5]);
    assert_eq!(diff.resolve(SourceTarget::Base(2), None).unwrap(), 1);
    assert_eq!(diff.resolve(SourceTarget::Head(2), None).unwrap(), 2);
    assert_eq!(diff.resolve(SourceTarget::Next, Some(2)).unwrap(), 5);
    assert_eq!(diff.resolve(SourceTarget::Previous, Some(2)).unwrap(), 5);
    assert_eq!(diff.resolve(SourceTarget::Next, Some(6)).unwrap(), 1);
}

#[test]
fn declarations_observe_only_pinned_head_source_and_skip_deleted_or_binary_files() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let store = SessionStore::new(AppHome(root.join("home")));
    source(
        root,
        "base",
        &[
            ("src/Gone.java", b"class Gone { void run() {} }"),
            ("src/Changed.java", b"class Changed { void run() {} }"),
            ("same.java", b"class Same { void run() {} }"),
        ],
    );
    source(
        root,
        "head",
        &[
            (
                "src/Changed.java",
                b"class Changed { void other() { run(); } }",
            ),
            ("src/Runner.java", b"class Runner {\r\n void run() {}\r\n}"),
            ("lib.rs", b"pub fn run() { }\n"),
            ("same.java", b"class Same { void run() {} }"),
            ("binary.java", b"\0class Binary { void run() {} }"),
            ("info.md", b"void run() {}"),
        ],
    );
    let opened = open_pair(root, &store);
    fs::write(root.join("head/src/Runner.java"), "class Unrelated {}").unwrap();
    let query = |name: Option<&str>, path: Option<&str>| {
        FilesDefinitionsOperation::execute(
            &store,
            opened.session_id.clone(),
            name.map(str::to_owned),
            path.map(|s| RepoRelativePath::parse(s).unwrap()),
        )
    };
    let report = query(Some("run"), None).unwrap();
    assert_eq!(report.files_searched, 3);
    assert_eq!(report.definitions.len(), 2);
    assert_eq!(report.definitions[0].path.as_str(), "lib.rs");
    let java = &report.definitions[1];
    assert_eq!(java.path.as_str(), "src/Runner.java");
    assert_eq!(java.declaration.qualified_name(), "Runner.run");
    assert_eq!(java.declaration.line, 2);
    let result = Command::new(env!("CARGO_BIN_EXE_teamy-git"))
        .current_dir(root)
        .env("TEAMY_GIT_HOME", store.app_home().as_os_str())
        .env("TEAMY_GIT_CACHE", root.join("cache"))
        .args([
            "--output-format",
            "json",
            "files",
            "definitions",
            "--session",
            "comparison",
            "--symbol",
            "run",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        facet_json::from_slice::<FilesDefinitionsReport>(&result.stdout).unwrap(),
        report
    );
    let outline = query(None, Some("src/Runner.java")).unwrap();
    assert_eq!(outline.definitions.len(), 2);
    assert_eq!(&outline.definitions[1], java);
    for invalid in ["info.md", "src/Gone.java", "same.java", "binary.java"] {
        query(None, Some(invalid)).unwrap_err();
    }
    query(None, None).unwrap_err();
    query(Some("run run"), None).unwrap_err();
}

#[test]
fn matched_children_keep_build_outputs_out_of_source_reviews() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    for side in ["base", "head"] {
        source(
            root,
            side,
            &[
                ("mc-1.21.1/src/main/File.java", side.as_bytes()),
                ("mc-1.21.1/build/output", side.as_bytes()),
                ("plain/README", side.as_bytes()),
                (".git/HEAD", b"ref: refs/heads/main"),
                ("file", b"file"),
            ],
        );
    }
    source(
        root,
        "base",
        &[("only-old/src/Old.java", b"a"), ("plain/src/test", b"b")],
    );
    source(root, "head", &[("only-new/src/New.java", b"c")]);
    let run = |cmd: &str, extra: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_teamy-git"))
            .current_dir(root)
            .env("TEAMY_GIT_HOME", root.join("home"))
            .env("TEAMY_GIT_CACHE", root.join("cache"))
            .args([
                "--output-format",
                "json",
                "review",
                cmd,
                "--base",
                "base",
                "--head",
                "head",
            ])
            .args(extra)
            .output()
            .unwrap()
    };
    let pairs = |extra: &[&str]| {
        let output = run("pairs", extra);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        facet_json::from_slice::<ReviewPairsReport>(&output.stdout).unwrap()
    };
    let listed = pairs(&[]);
    assert_eq!(listed.base_only, ["only-old"]);
    assert_eq!(listed.head_only, ["only-new"]);
    assert_eq!(listed.pairs.len(), 2);
    assert_eq!(listed.pairs[0].source.as_deref(), Some("mc-1.21.1/src"));
    assert_eq!(listed.pairs[1].name, "plain");
    assert_eq!(listed.pairs[1].source, None);
    assert_eq!(pairs(&["--query", "SRC MC-1.21"]).pairs, &listed.pairs[..1]);
    assert_eq!(pairs(&["--query", "only"]).base_only, ["only-old"]);
    assert!(!root.join("home/snapshots").exists());
    assert_eq!(
        Path::new(&listed.resolve("plain").unwrap().head),
        root.join("head/plain")
    );
    for invalid in [
        "",
        "only-new",
        "plain/src",
        "mc-1.21.1/build",
        ".git",
        "../base",
        r"..\head",
        "/absolute",
        "C:/",
    ] {
        assert!(listed.resolve(invalid).is_err(), "accepted {invalid}");
    }
    let bad = run("folders", &["--pair", "only-old"]);
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("No matching folder pair"));
    assert!(!root.join("home/snapshots").exists());
    let output = run("folders", &["--pair", r"mc-1.21.1\src"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let opened = facet_json::from_slice::<ReviewOpenReport>(&output.stdout).unwrap();
    assert_eq!(opened.file_count, 1);
    assert_eq!(
        Path::new(&opened.source.folders.unwrap().head),
        root.join("head/mc-1.21.1/src").canonicalize().unwrap()
    );
}

#[cfg(unix)]
#[test]
fn matched_children_skip_symlinks_at_both_levels() {
    use std::os::unix::fs::symlink;
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    for side in ["base", "head"] {
        let parent = root.join(side);
        fs::create_dir_all(parent.join("version")).unwrap();
        symlink(root, parent.join("version/src")).unwrap();
        symlink(root, parent.join("loop")).unwrap();
    }
    let listed = ReviewPairsOperation::execute(&root.join("base"), &root.join("head")).unwrap();
    assert_eq!(listed.pairs.len(), 1);
    assert_eq!(listed.pairs[0].name, "version");
    assert_eq!(listed.pairs[0].source, None);
}
