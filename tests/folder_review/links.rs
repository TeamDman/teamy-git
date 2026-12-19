use super::ok;
use super::open_pair;
use super::run;
use super::source;
use std::fs;
use teamy_git::document::LinkTarget;
use teamy_git::domain::RepoRelativePath;
use teamy_git::operations::FilesLinksReport;
use teamy_git::paths::AppHome;
use teamy_git::store::SessionStore;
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
