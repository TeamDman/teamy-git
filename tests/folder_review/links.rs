use super::ok;
use super::open_pair;
use super::run;
use super::source;
use gix::hash::Kind;
use std::fs;
use std::path::Path;
use std::process::Output;
use teamy_git::document::LinkTarget;
use teamy_git::domain::DiffSide;
use teamy_git::domain::LineEnding;
use teamy_git::domain::RepoRelativePath;
use teamy_git::domain::SyntaxKind;
use teamy_git::operations::FilesLinksReport;
use teamy_git::operations::FilesPreviewReport;
use teamy_git::operations::LinkStatus;
use teamy_git::operations::LinkValidation;
use teamy_git::paths::AppHome;
use teamy_git::store::SessionStore;
use teamy_git_fixtures::commit;
use teamy_git_fixtures::init;
use teamy_git_fixtures::init_with_hash;
use teamy_git_fixtures::snapshot;
use tempfile::TempDir;

#[test]
fn link_numbers_and_destinations_come_from_pinned_markdown() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let original=b"# Table of contents\n\n* [Chapter](./chapter.md#install)\n* [web](https://example.org/)\n* [unsafe](../../outside.md)\n* [pinned](https://github.com/org/name/blob/abcdabcdabcdabcdabcdabcdabcdabcdabcdabcd/src/lib.rs#L22)";
    source(root, "base", &[("src/old.md", b"missing")]);
    source(
        root,
        "head",
        &[
            ("src/SUMMARY.md", original),
            ("binary.md", b"\0"),
            ("src/chapter.md", b"# Install"),
            ("code.rs", b"// [no](x)"),
        ],
    );
    let store = SessionStore::new(AppHome(root.join("home")));
    let session = open_pair(root, &store);
    fs::write(
        root.join("head/src/SUMMARY.md"),
        b"* [Changed](not-there.md)",
    )
    .unwrap();
    let args = |path| ["files", "links", "--session", "comparison", "--path", path];
    let output = ok(root, &args("src/SUMMARY.md"));
    let report = facet_json::from_slice::<FilesLinksReport>(&output).unwrap();
    assert_eq!(report.session_revision, session.session_revision);
    assert_eq!(report.headings[0].fragment, "table-of-contents");
    assert_eq!(report.links.len(), 4);
    assert!(!report.links_truncated);
    assert!(report.validation.is_none());
    let first = &report.links[0];
    assert_eq!(first.number, 1);
    assert_eq!(first.line, 3);
    assert_eq!(first.label, "Chapter");
    assert_eq!(
        &original[first.source_bytes.start..first.source_bytes.end],
        b"[Chapter](./chapter.md#install)"
    );
    assert_eq!(
        first.target,
        LinkTarget::Local {
            path: RepoRelativePath::parse("src/chapter.md").unwrap(),
            fragment: Some("install".into())
        }
    );
    assert_eq!(report.links[1].target, LinkTarget::External);
    assert_eq!(report.links[2].target, LinkTarget::Unsupported);
    assert!(matches!(report.links[3].target, LinkTarget::Github { .. }));
    for path in ["src/old.md", "binary.md", "code.rs", "missing.md"] {
        assert!(!run(root, &args(path)).status.success());
    }
}

fn preview(root: &Path, path: &str, more: &[&str]) -> Output {
    let mut args = vec!["files", "preview", "--session", "docs", "--path", path];
    args.extend_from_slice(more);
    run(root, &args)
}

fn read(root: &Path, path: &str, more: &[&str]) -> FilesPreviewReport {
    let output = preview(root, path, more);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    facet_json::from_slice(&output.stdout).unwrap()
}

fn book(root: &Path) -> String {
    let docs = root.join("docs");
    let code = root.join("code");
    fs::create_dir(&docs).unwrap();
    fs::create_dir(&code).unwrap();
    init(&docs);
    init_with_hash(&code, Kind::Sha256);
    source(
        root,
        "code",
        &[(
            "src/lib.rs",
            b"// intro\r\npub fn test() {\r\n    run();\r\n}\n",
        )],
    );
    let commit_id = commit(&code);
    fs::write(code.join("src/lib.rs"), b"contents on a different commit").unwrap();
    let _ = commit(&code);
    source(
        root,
        "docs",
        &[
            (
                "src/other doc.md",
                b"# Title\n\n## How?\n\n## How?\n\nbody\n",
            ),
            ("asset", b"\0"),
            ("bad", b"\xff"),
            ("empty", b""),
        ],
    );
    let base = commit(&docs);
    let md = format!(
        "# Read\n\n[details](other%20doc.md#how-1)\n[code](https://github.com/test/lib/blob/{commit_id}/src/lib.rs#L2-L3)\n[bad](#bad)\n[ext](https://example.org)\n[unavailable](other%20doc.md#L1-L20)\n[missing](ignored)\n"
    );
    source(root, "docs", &[("src/intro.md", md.as_bytes())]);
    let head = commit(&docs);
    ok(
        root,
        &[
            "review",
            "open",
            "--repo",
            "docs",
            "--base",
            &base,
            "--head",
            &head,
            "--session",
            "docs",
        ],
    );
    fs::write(docs.join("src/other doc.md"), b"uncommitted").unwrap();
    fs::write(docs.join("src/ignored"), b"untracked").unwrap();
    commit_id
}

#[test]
fn resolves_pinned_unmodified_paths_and_rejects_missing_links() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    book(root);
    let path = "src/intro.md";
    let report = read(
        root,
        path,
        &["--link", "1", "--context", "0", "--if-revision", "1"],
    );
    assert_eq!(report.path.as_str(), "src/other doc.md");
    assert_eq!(report.line_count, 7);
    assert_eq!(report.lines.len(), 1);
    assert_eq!(report.lines[0].text, "## How?");
    assert_eq!(report.heading, Some(3));
    assert_eq!(report.lines[0].head_line, Some(5));
    assert_eq!(read(root, "empty", &["--context", "1"]).line_count, 0);
    let direct = read(
        root,
        "src/other doc.md",
        &["--line", "5", "--end-line", "6", "--context", "1"],
    );
    assert_eq!(direct.lines.len(), 4);
    assert_eq!(direct.lines[3].text, "body");
    for path in [
        "asset",
        "bad",
        "src",
        "src/ignored",
        "missing",
        "../outside",
    ] {
        assert!(!preview(root, path, &[]).status.success(), "{path}");
    }
    for number in ["0", "2", "3", "4", "5", "6", "7"] {
        assert!(
            !preview(root, path, &["--link", number]).status.success(),
            "link {number}"
        );
    }
    for options in [
        &["--if-revision", "99"][..],
        &["--link", "1", "--line", "1"],
        &["--end-line", "1"],
        &["--link", "1", "--repo", "code"],
        &["--link", "2", "--repo", "docs"],
    ] {
        assert!(
            !preview(root, path, options).status.success(),
            "{options:?}"
        );
    }
}

#[test]
fn follows_an_exact_pin_in_a_different_repository_without_using_its_checkout() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let id = book(root);
    let path = "src/intro.md";
    let docs = snapshot(&root.join("docs"));
    let code = snapshot(&root.join("code"));
    let report = read(
        root,
        path,
        &[
            "--link",
            "2",
            "--repo",
            "code",
            "--context",
            "0",
            "--syntax",
        ],
    );
    assert_eq!(report.repository, "test/lib");
    assert_eq!(report.commit.as_str(), id);
    assert_eq!(report.path.as_str(), "src/lib.rs");
    assert_eq!(report.line_count, 4);
    assert_eq!(report.lines.len(), 2);
    assert_eq!(report.lines[0].text, "pub fn test() {");
    assert!(
        report.lines[0]
            .syntax
            .iter()
            .any(|span| span.kind == SyntaxKind::Keyword)
    );
    assert_eq!(report.lines[1].text, "    run();");
    ok(root, &["workspace", "add", "--root", "code/src"]);
    assert!(!preview(root, path, &["--link", "2"]).status.success());
    ok(root, &["workspace", "add", "--root", "code"]);
    let automatic = read(root, path, &["--link", "2", "--context", "0", "--syntax"]);
    assert_eq!(automatic, report);
    assert_eq!(docs, snapshot(&root.join("docs")));
    assert_eq!(code, snapshot(&root.join("code")));
}

fn check(root: &Path, session: &str, path: &str, more: &[&str]) -> LinkValidation {
    let mut args = vec![
        "files",
        "links",
        "--session",
        session,
        "--path",
        path,
        "--check",
    ];
    args.extend_from_slice(more);
    let report = facet_json::from_slice::<FilesLinksReport>(&ok(root, &args)).unwrap();
    let validation = report.validation.unwrap();
    assert_eq!(validation.results.len(), report.links.len());
    assert_eq!(
        validation.verified + validation.problems + validation.unchecked,
        report.links.len()
    );
    for (link, result) in report.links.iter().zip(&validation.results) {
        assert_eq!(link.number, result.number);
    }
    validation
}

#[test]
fn verifies_pinned_fragments_and_distinguishes_missing_commits_from_problems() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    book(root);
    let docs = snapshot(&root.join("docs"));
    let code = snapshot(&root.join("code"));
    let path = "src/intro.md";
    let local = check(root, "docs", path, &[]);
    assert_eq!((local.verified, local.problems, local.unchecked), (1, 3, 2));
    assert_eq!(
        local.results.iter().map(|r| r.status).collect::<Vec<_>>(),
        [
            LinkStatus::Verified,
            LinkStatus::MissingCommit,
            LinkStatus::UnresolvedFragment,
            LinkStatus::External,
            LinkStatus::OutsideFile,
            LinkStatus::MissingFile
        ]
    );
    assert_eq!(local.results[0].focus.unwrap().start_line, 5);
    assert_eq!(local.results[4].line_count, Some(7));
    assert_eq!(local.results[0].blob_id, local.results[4].blob_id);
    let explicit = check(root, "docs", path, &["--repo", "code"]);
    assert_eq!(explicit.verified, 2);
    assert_eq!(explicit.results[1].line_count, Some(4));
    assert_eq!(
        explicit.results[1].blob_id.as_ref().unwrap().as_str().len(),
        64
    );
    assert_eq!(explicit.results[1].focus.unwrap().line_count(), 2);
    ok(root, &["workspace", "add", "--root", "code"]);
    assert_eq!(check(root, "docs", path, &[]), explicit);
    let args = [
        "files",
        "links",
        "--session",
        "docs",
        "--path",
        path,
        "--repo",
        "code",
    ];
    assert!(!run(root, &args).status.success());
    let missing = [
        "files",
        "links",
        "--session",
        "docs",
        "--path",
        path,
        "--check",
        "--repo",
        "missing",
    ];
    assert!(!run(root, &missing).status.success());
    assert_eq!(docs, snapshot(&root.join("docs")));
    assert_eq!(code, snapshot(&root.join("code")));
}

#[test]
fn missing_files_outside_a_folder_snapshot_are_inconclusive() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    source(root, "base", &[("same.md", b"unchanged")]);
    source(root,"head",&[
        ("same.md", b"unchanged"),
        ("book.md",b"[Absent](same.md) [File](asset) [Binary](asset#L1) [Escape](../outside.md) [Line](book.md#L1)"),
        ("asset",b"\0")
    ]);
    let store = SessionStore::new(AppHome(root.join("home")));
    let _ = open_pair(root, &store);
    let verification = check(root, "comparison", "book.md", &[]);
    assert_eq!(
        (
            verification.verified,
            verification.problems,
            verification.unchecked
        ),
        (2, 0, 3)
    );
    assert_eq!(verification.results[0].status, LinkStatus::OutsideSnapshot);
    assert_eq!(verification.results[1].status, LinkStatus::Verified);
    assert_eq!(verification.results[2].status, LinkStatus::Unavailable);
    assert_eq!(verification.results[3].status, LinkStatus::Unsupported);
    assert_eq!(verification.results[4].focus.unwrap().start_line, 1);
}

#[test]
fn link_budgets_keep_results_aligned_and_skip_overflow_targets() {
    use std::fmt::Write;
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let mut text = String::new();
    // The last citation reuses the first object, after 32 different commits.
    for index in (1..=33).chain([1]) {
        writeln!(
            text,
            "[code](https://github.com/org/repo/blob/{index:040x}/f.rs#L1)"
        )
        .unwrap();
    }
    text.push_str("[Large](big.md#L1) [Download](big.md) [Local](summary.md#L1)\n");
    source(root, "base", &[("old.md", b"before")]);
    source(
        root,
        "head",
        &[
            ("summary.md", text.as_bytes()),
            ("big.md", &vec![b'x'; 2 * 1024 * 1024 + 1]),
        ],
    );
    let store = SessionStore::new(AppHome(root.join("home")));
    let _ = open_pair(root, &store);
    let checked = check(root, "comparison", "summary.md", &[]);
    assert_eq!(checked.results.len(), 37);
    assert!(
        checked.results[..32]
            .iter()
            .all(|r| r.status == LinkStatus::MissingCommit)
    );
    assert_eq!(checked.results[32].status, LinkStatus::LimitReached);
    assert_eq!(checked.results[33].status, LinkStatus::MissingCommit);
    assert_eq!(checked.results[34].status, LinkStatus::LimitReached);
    assert_eq!(checked.results[35].status, LinkStatus::Verified);
    assert_eq!(checked.results[36].status, LinkStatus::Verified);
}

#[test]
fn preview_uses_the_merge_base_and_reports_side_specific_raw_coordinates() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = root.join("docs");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    let key = "old.rs";
    let prefix = "// é🎮\r\n";
    let body = "fn old_version() {}";
    let original = format!("{prefix}{body}\r\n");
    fs::write(repo.join(key), &original).unwrap();
    let common = commit(&repo);
    fs::write(repo.join(key), "fn base_branch_tip() {}").unwrap();
    let base = commit(&repo);
    fs::write(repo.join(key), "fn new_version() {}").unwrap();
    let head = commit(&repo);
    ok(
        root,
        &[
            "review",
            "open",
            "--session",
            "docs",
            "--repo",
            "docs",
            "--base",
            &base,
            "--merge-base",
            &common,
            "--head",
            &head,
        ],
    );
    fs::write(repo.join(key), "fn local() {}").unwrap();
    let before = snapshot(&repo);
    let old = read(
        root,
        key,
        &[
            "--side",
            "base",
            "--line",
            "2",
            "--syntax",
            "--context",
            "0",
        ],
    );
    assert_eq!(old.side, DiffSide::Base);
    assert_eq!(old.commit.as_str(), common);
    assert_ne!(old.commit.as_str(), base);
    assert_eq!(old.lines.len(), 1);
    let line = &old.lines[0];
    assert_eq!((line.base_line, line.head_line), (Some(2), None));
    assert_eq!(line.ending, LineEnding::Crlf);
    assert_eq!(line.text, body);
    let bytes = line.base_bytes.unwrap();
    assert_eq!(bytes.start, prefix.len());
    assert_eq!(&original[bytes.start..bytes.end], body);
    assert_eq!(line.head_bytes, None);
    assert!(
        line.syntax
            .iter()
            .any(|span| span.kind == SyntaxKind::Keyword
                && &line.text[span.bytes.start..span.bytes.end] == "fn")
    );
    let current = read(root, key, &[]);
    assert_eq!(current.side, DiffSide::Head);
    assert_eq!(current.commit.as_str(), head);
    assert_eq!(current.lines[0].text, "fn new_version() {}");
    assert_eq!(current, read(root, key, &["--side", "head"]));
    assert!(
        !preview(root, key, &["--side", "base", "--link", "1"])
            .status
            .success()
    );
    assert_eq!(before, snapshot(&repo));
}
