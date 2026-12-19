use super::ok;
use super::open_pair;
use super::run;
use super::source;
use gix::hash::Kind;
use std::fs;
use std::path::Path;
use std::process::Output;
use teamy_git::document::LinkTarget;
use teamy_git::domain::RepoRelativePath;
use teamy_git::domain::SyntaxKind;
use teamy_git::operations::FilesLinksReport;
use teamy_git::operations::FilesPreviewReport;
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
