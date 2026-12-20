use super::ok;
use super::run;
use super::source;
use std::fs;
use std::path::Path;
use teamy_git::domain::DefinitionScope;
use teamy_git::domain::DiffSide;
use teamy_git::domain::GitObjectId;
use teamy_git::domain::RepoRelativePath;
use teamy_git::domain::SessionId;
use teamy_git::operations::DefinitionCache;
use teamy_git::operations::FilesDefinitionsOperation;
use teamy_git::operations::FilesDefinitionsReport;
use teamy_git::operations::FilesDefinitionsRequest;
use teamy_git::operations::FilesPreviewReport;
use teamy_git::operations::SessionUpdateComparisonOperation;
use teamy_git::operations::SessionUpdateComparisonRequest;
use teamy_git::paths::AppHome;
use teamy_git::store::SessionStore;
use teamy_git_fixtures::commit;
use teamy_git_fixtures::init;
use teamy_git_fixtures::snapshot;
use tempfile::TempDir;

const FIND: &[&str] = &["files", "definitions", "--session", "book"];

fn definitions(root: &Path, args: &[&str]) -> FilesDefinitionsReport {
    facet_json::from_slice(&ok(root, &[FIND, args].concat())).unwrap()
}

fn review(root: &Path) {
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    source(
        root,
        "repo",
        &[
            (
                "a/Stable.java",
                b"class Stable {\r\n  void help() {}\r\n  void run() {}\r\n}",
            ),
            ("src/Call.java", b"class Call {}"),
            ("doc.md", b"function help() {}"),
            ("weird.ts", b"\xff function help(){}"),
            ("binary.rs", b"\0fn help(){}"),
            ("long.js", &vec![b'a'; 2 * 1024 * 1024 + 1]),
            ("many.ts", &vec![b'\n'; 100_001]),
        ],
    );
    let base = commit(&repo);
    fs::write(
        repo.join("src/Call.java"),
        "class Call { void run() { help(); } }",
    )
    .unwrap();
    let head = commit(&repo);
    ok(
        root,
        &[
            "review",
            "open",
            "--session",
            "book",
            "--repo",
            "repo",
            "--base",
            &base,
            "--head",
            &head,
        ],
    );
    source(
        root,
        "repo",
        &[
            ("a/Stable.java", b"class NotInTheReview {}"),
            ("untracked.ts", b"function help() {}"),
        ],
    );
}

#[test]
fn changes_first_and_full_head_use_only_the_saved_commit() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    review(root);
    let before = snapshot(&root.join("repo"));
    let pick = definitions(root, &["--symbol", "run"]);
    assert_eq!(pick.scope, DefinitionScope::Auto);
    assert!(!pick.searched_unchanged);
    assert_eq!(pick.files_searched, 1);
    assert_eq!(pick.definitions.len(), 1);
    assert!(!pick.definitions[0].unchanged);
    let changed = definitions(root, &["--symbol", "help", "--scope", "changed"]);
    assert_eq!(changed.scope, DefinitionScope::Changed);
    assert!(!changed.searched_unchanged);
    assert_eq!(changed.definitions, []);

    let wider = definitions(root, &["--symbol", "help"]);
    assert!(wider.searched_unchanged);
    assert_eq!(wider.files_searched, 2);
    assert_eq!(wider.skipped_unchanged, 4);
    assert_eq!(wider.definitions.len(), 1);
    let hit = &wider.definitions[0];
    assert!(hit.unchanged);
    assert_eq!(hit.path.as_str(), "a/Stable.java");
    assert_eq!(hit.declaration.qualified_name(), "Stable.help");
    assert_eq!(hit.declaration.line, 2);
    let preview: FilesPreviewReport = facet_json::from_slice(&ok(
        root,
        &[
            "files",
            "preview",
            "--session",
            "book",
            "--path",
            hit.path.as_str(),
        ],
    ))
    .unwrap();
    assert_eq!(preview.blob_id, hit.blob_id);
    assert_eq!(preview.commit, wider.comparison.head);
    assert_eq!(preview.lines[1].text, "  void help() {}");

    let full = definitions(root, &["--symbol", "run", "--scope", "head"]);
    assert_eq!(full.scope, DefinitionScope::Head);
    assert!(full.searched_unchanged);
    assert_eq!(full.files_searched, 2);
    assert_eq!(full.definitions.len(), 2);
    assert_eq!(
        full.definitions[0].declaration.qualified_name(),
        "Stable.run"
    );
    assert_eq!(full.definitions[1], pick.definitions[0]);
    assert_eq!(
        definitions(root, &["--symbol", "NotInTheReview"]).definitions,
        []
    );
    assert_eq!(before, snapshot(&root.join("repo")));
}

#[test]
fn single_path_outlines_do_not_scan_other_files_or_read_checkout_only_entries() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    review(root);
    let outline = definitions(root, &["--path", "a/Stable.java"]);
    assert_eq!(outline.files_searched, 1);
    assert_eq!(outline.skipped_unchanged, 0);
    assert_eq!(outline.definitions.len(), 3);
    assert!(outline.definitions.iter().all(|m| m.unchanged));
    let narrow = definitions(
        root,
        &[
            "--path",
            "a/Stable.java",
            "--symbol",
            "help",
            "--scope",
            "head",
        ],
    );
    assert_eq!(narrow.definitions, outline.definitions[1..2]);
    let changed = definitions(
        root,
        &[
            "--scope",
            "head",
            "--path",
            "src/Call.java",
            "--symbol",
            "help",
        ],
    );
    assert_eq!(changed.files_searched, 1);
    assert_eq!(changed.definitions, []);
    let omitted = run(
        root,
        &[FIND, &["--scope", "changed", "--path", "a/Stable.java"]].concat(),
    );
    assert!(!omitted.status.success());
    for path in [
        "long.js",
        "many.ts",
        "weird.ts",
        "binary.rs",
        "untracked.ts",
        "doc.md",
        "../bad.ts",
    ] {
        let result = run(root, &[FIND, &["--path", path]].concat());
        assert!(!result.status.success(), "unexpected outline of {path}");
    }
}

#[test]
fn folder_snapshots_never_widen_to_the_live_source() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    for name in ["base", "head"] {
        source(root, name, &[("same.ts", b"function help() {}")]);
    }
    source(
        root,
        "base",
        &[("old.ts", b"function removed() { help(); }")],
    );
    source(root, "head", &[("call.ts", b"help()")]);
    ok(
        root,
        &[
            "review",
            "folders",
            "--base",
            "base",
            "--head",
            "head",
            "--session",
            "book",
        ],
    );
    let auto = definitions(root, &["--symbol", "help"]);
    assert!(!auto.searched_unchanged);
    assert_eq!(auto.definitions, []);
    fs::write(root.join("base/old.ts"), "function edited() {}").unwrap();
    let old = definitions(root, &["--side", "base", "--symbol", "removed"]);
    assert_eq!(old.total_count, 1);
    assert_eq!(old.definitions[0].path.as_str(), "old.ts");
    assert!(!old.searched_unchanged);
    for side in ["head", "base"] {
        let denied = run(
            root,
            &[FIND, &["--scope", side, "--symbol", "help"]].concat(),
        );
        assert!(!denied.status.success());
        assert!(String::from_utf8_lossy(&denied.stderr).contains("only changed paths"));
    }
}

#[test]
fn template_matches_point_at_original_bytes_and_only_selected_syntax() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    source(root, "base", &[("src/Panel.java", b"class Panel {}")]);
    let text = "{% project_file_if dev %}\r\n{% if a %}\r\nclass Panel extends A {\r\n{% else %}\r\nclass Panel extends B {\r\n{% endif %}\r\n    /* é🎮 */ void draw() {}\r\n}\r\n";
    source(root, "head", &[("src/Panel.java", text.as_bytes())]);
    ok(
        root,
        &[
            "review",
            "folders",
            "--base",
            "base",
            "--head",
            "head",
            "--session",
            "book",
        ],
    );
    let report = definitions(root, &["--path", "src/Panel.java"]);
    assert_eq!(report.definitions.len(), 3);
    assert!(
        report
            .definitions
            .iter()
            .all(|item| item.template && !item.unchanged)
    );
    let exact = definitions(root, &["--symbol", "draw"]);
    assert_eq!(exact.definitions, report.definitions[2..]);
    let declaration = &exact.definitions[0].declaration;
    assert_eq!(declaration.line, 7);
    assert_eq!(declaration.column, 19);
    assert_eq!(&text[declaration.byte_start..declaration.byte_end], "draw");
    let headers = definitions(root, &["--symbol", "Panel"]);
    assert_eq!(headers.definitions, report.definitions[..2]);
    assert_eq!(
        headers.definitions[0]
            .declaration
            .template_branch
            .as_deref(),
        Some("if a")
    );
    assert_eq!(
        headers.definitions[1]
            .declaration
            .template_branch
            .as_deref(),
        Some("else")
    );
    assert_eq!(declaration.parameters.as_deref(), Some("()"));
    assert_eq!(declaration.template_branch, None);
    let named = definitions(
        root,
        &["--path", "src/Panel.java", "--query", "method  Dra"],
    );
    assert_eq!(named.outline_query.as_deref(), Some("method  Dra"));
    assert_eq!(named.total_count, 3);
    assert_eq!(named.definitions, exact.definitions);
    let alternate = definitions(root, &["--path", "src/Panel.java", "--query", "eLSE class"]);
    assert_eq!(alternate.definitions, report.definitions[1..2]);
    for args in [
        &["--query", "term"][..],
        &[
            "--symbol",
            "draw",
            "--path",
            "src/Panel.java",
            "--query",
            "draw",
        ],
        &["--path", "src/Panel.java", "--query", "a\nb"],
        &["--path", "src/Panel.java", "--query", &"x".repeat(257)],
    ] {
        assert!(!run(root, &[FIND, args].concat()).status.success());
    }
}

#[test]
fn duplicate_blobs_keep_each_path_and_its_own_grammar_and_template_context() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    let code = b"class Demo { void shared() {} }\n{% if option %}\n// dev\n{% endif %}\n";
    let files = [
        "a-liquid-template/A.java",
        "b-liquid-template/Demo.java",
        "c/Demo.java",
        "d/Demo.rs",
    ];
    for file in files {
        source(root, "repo", &[(file, code)]);
    }
    source(
        root,
        "repo",
        &[
            ("binary.rs", b"\0x"),
            ("binary2.java", b"\0x"),
            ("notes.md", b"old"),
        ],
    );
    let base = commit(&repo);
    fs::write(repo.join("notes.md"), "new").unwrap();
    let head = commit(&repo);
    ok(
        root,
        &[
            "review",
            "open",
            "--session",
            "book",
            "--repo",
            "repo",
            "--base",
            &base,
            "--head",
            &head,
        ],
    );
    let full = definitions(root, &["--symbol", "shared"]);
    assert_eq!(full.files_searched, 4);
    assert_eq!(full.skipped_unchanged, 2);
    assert_eq!(full.total_count, 3);
    let single: Vec<_> = files
        .into_iter()
        .flat_map(|path| definitions(root, &["--path", path, "--symbol", "shared"]).definitions)
        .collect();
    assert_eq!(full.definitions, single);
    for (i, hit) in single.iter().enumerate() {
        assert_eq!(hit.path.as_str(), files[i]);
        assert_eq!(hit.blob_id, single[0].blob_id);
        assert_eq!(hit.template, i < 2);
        assert!(hit.unchanged);
    }
}

#[test]
fn cached_definitions_respect_scope_path_revision_and_comparison() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    review(root);
    let store = SessionStore::new(AppHome(root.join("home")));
    let session = SessionId::parse("book").unwrap();
    let mut cache = DefinitionCache::default();
    let mut query = |name: &str, path: Option<&str>, scope: DefinitionScope| {
        let request = FilesDefinitionsRequest {
            side: scope.pinned_side().unwrap_or_default(),
            session_id: session.clone(),
            symbol: Some(name.into()),
            path: path.map(|p| RepoRelativePath::parse(p).unwrap()),
            scope,
        };
        let live =
            FilesDefinitionsOperation::lookup(&store, request.clone(), Some(&mut cache)).unwrap();
        let standalone = FilesDefinitionsOperation::lookup(&store, request, None).unwrap();
        assert_eq!(live, standalone);
        live
    };
    let first = query("help", None, DefinitionScope::Auto);
    assert_eq!(first.total_count, 1);
    assert_eq!(query("help", None, DefinitionScope::Changed).total_count, 0);
    assert_eq!(query("run", None, DefinitionScope::Head).total_count, 2);
    assert_eq!(
        query("run", Some("a/Stable.java"), DefinitionScope::Head).total_count,
        1
    );
    assert_eq!(query("run", None, DefinitionScope::Auto).total_count, 1);
    assert_eq!(query("help", None, DefinitionScope::Auto), first);

    let repo = root.join("repo");
    fs::write(repo.join("untracked.ts"), "function wave() {}").unwrap();
    let head = GitObjectId::parse(commit(&repo)).unwrap();
    SessionUpdateComparisonOperation::execute(
        &store,
        SessionUpdateComparisonRequest {
            session_id: session.clone(),
            expected_revision: first.session_revision,
            base: first.comparison.head.clone(),
            merge_base: None,
            head: head.clone(),
        },
    )
    .unwrap();

    let updated = query("help", None, DefinitionScope::Auto);
    assert_eq!(updated.total_count, 0);
    assert_eq!(updated.comparison.head, head);
    assert_ne!(first.session_revision, updated.session_revision);
    assert_eq!(query("wave", None, DefinitionScope::Auto).total_count, 1);
    let existing = query("run", None, DefinitionScope::Head);
    assert_eq!(existing.total_count, 1);
    assert!(existing.definitions[0].unchanged);
    assert_eq!(existing.definitions[0].path.as_str(), "src/Call.java");
}

const OLD: &str = "// é🎮\r\nfn older() {}\r\n";

fn historical_review(root: &Path) -> String {
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    source(
        root,
        "repo",
        &[
            ("A.java", b"class Renamed { void same() {} }"),
            ("B.rs", OLD.as_bytes()),
            ("C.rs", b"fn same() {}"),
            ("D.ts", b"function same() {}"),
        ],
    );
    let common = commit(&repo);
    fs::write(repo.join("B.rs"), "fn tip() {}").unwrap();
    let base = commit(&repo);
    fs::rename(repo.join("A.java"), repo.join("Z.java")).unwrap();
    fs::write(repo.join("B.rs"), "fn newer() {}").unwrap();
    fs::remove_file(repo.join("C.rs")).unwrap();
    fs::write(repo.join("E.rs"), "fn added() {}").unwrap();
    let head = commit(&repo);
    ok(
        root,
        &[
            "review",
            "open",
            "--repo",
            "repo",
            "--session",
            "book",
            "--base",
            &base,
            "--merge-base",
            &common,
            "--head",
            &head,
        ],
    );
    fs::write(repo.join("B.rs"), "fn local() {}").unwrap();
    common
}

#[test]
fn base_definitions_use_merge_base_names_and_never_search_the_checkout() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let common = historical_review(root);
    let repo = root.join("repo");
    let before = snapshot(&repo);

    let old = definitions(root, &["--path", "B.rs", "--side", "base"]);
    assert_eq!(old.side, DiffSide::Base);
    assert_eq!(old.comparison.commit(old.side).as_str(), common);
    assert_eq!(old.total_count, 1);
    let hit = &old.definitions[0].declaration;
    assert_eq!(&OLD[hit.byte_start..hit.byte_end], "older");
    assert_eq!((hit.line, hit.column), (2, 4));

    let diff = definitions(root, &["--symbol", "same", "--side", "base"]);
    assert!(!diff.searched_unchanged);
    assert_eq!(diff.files_searched, 3);
    let paths = |r: &FilesDefinitionsReport| {
        r.definitions
            .iter()
            .map(|h| h.path.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(paths(&diff), ["A.java", "C.rs"]);
    let full = definitions(root, &["--symbol", "same", "--scope", "base"]);
    assert_eq!(full.side, DiffSide::Base);
    assert_eq!(paths(&full), ["A.java", "C.rs", "D.ts"]);
    assert!(full.definitions[2].unchanged);
    let rename = definitions(
        root,
        &[
            "--path", "A.java", "--side", "base", "--scope", "changed", "--query", "same",
        ],
    );
    assert_eq!(rename.definitions, [diff.definitions[0].clone()]);
    let new = definitions(root, &["--symbol", "same", "--scope", "head"]);
    assert_eq!(new.side, DiffSide::Head);
    assert_eq!(paths(&new), ["D.ts", "Z.java"]);
    assert_eq!(new.definitions[1].blob_id, diff.definitions[0].blob_id);
    for args in [
        &["--side", "base", "--path", "E.rs"][..],
        &["--side", "base", "--path", "Z.java"],
        &["--side", "head", "--path", "C.rs"],
        &["--scope", "head", "--side", "base", "--symbol", "same"],
        &["--scope", "base", "--side", "head", "--symbol", "same"],
    ] {
        assert!(
            !run(root, &[FIND, args].concat()).status.success(),
            "{args:?}"
        );
    }
    assert_eq!(snapshot(&repo), before);
}

#[test]
fn definition_cache_separates_identical_questions_on_opposite_sides() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    review(root);
    let store = SessionStore::new(AppHome(root.join("home")));
    let mut cache = DefinitionCache::default();
    for side in [
        DiffSide::Base,
        DiffSide::Head,
        DiffSide::Base,
        DiffSide::Head,
    ] {
        let request = FilesDefinitionsRequest {
            session_id: SessionId::parse("book").unwrap(),
            scope: DefinitionScope::Auto,
            side,
            path: None,
            symbol: Some("run".into()),
        };
        let result = FilesDefinitionsOperation::lookup(&store, request, Some(&mut cache)).unwrap();
        assert_eq!(result.side, side);
        assert_eq!(result.searched_unchanged, side == DiffSide::Base);
        assert_eq!(result.total_count, 1);
        let owner = if side == DiffSide::Base {
            "Stable.run"
        } else {
            "Call.run"
        };
        assert_eq!(result.definitions[0].declaration.qualified_name(), owner);
    }
}
