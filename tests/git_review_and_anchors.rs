use sha2::Digest;
use sha2::Sha256;
use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use teamy_git::document::DocumentBlock;
use teamy_git::document::DocumentBlockKind;
use teamy_git::document::DocumentContentState;
use teamy_git::document::ReviewDocument;
use teamy_git::domain::AnchorResolutionError;
use teamy_git::domain::BlobId;
use teamy_git::domain::ByteRange;
use teamy_git::domain::ChangedFile;
use teamy_git::domain::ComparisonIdentity;
use teamy_git::domain::FileChangeKind;
use teamy_git::domain::GitObjectId;
use teamy_git::domain::LineRange;
use teamy_git::domain::NonAnchorableReason;
use teamy_git::domain::RenderMode;
use teamy_git::domain::RepoRelativePath;
use teamy_git::domain::ReviewAnchor;
use teamy_git::domain::ReviewSource;
use teamy_git::git_review::GitReviewError;
use teamy_git::git_review::GitReviewReader;
use teamy_git::git_review::LoadedBlobContent;
use tempfile::TempDir;

fn meta() -> ReviewSource {
    ReviewSource {
        repo_path: "fixture".into(),
        folders: None,
        remote_url: None,
        pr_number: None,
    }
}

fn comparison() -> ComparisonIdentity {
    ComparisonIdentity {
        base: GitObjectId::parse("1".repeat(40)).unwrap(),
        merge_base: GitObjectId::parse("2".repeat(40)).unwrap(),
        head: GitObjectId::parse("3".repeat(40)).unwrap(),
    }
}

fn document(text: &str, mode: RenderMode) -> ReviewDocument {
    ReviewDocument::from_utf8(
        RepoRelativePath::parse("story.md").unwrap(),
        None,
        BlobId::parse("a".repeat(40)).unwrap(),
        text.into(),
        &[],
        &[],
        mode,
    )
}

fn blocks(doc: &ReviewDocument) -> &[DocumentBlock] {
    let DocumentContentState::Anchorable { blocks, .. } = &doc.state else {
        panic!("expected source")
    };
    blocks
}

fn select(doc: &ReviewDocument, range: Range<usize>) -> ReviewAnchor {
    doc.build_anchor(meta(), comparison(), 0, range).unwrap()
}

#[test]
fn markdown_tables_keep_empty_cells_and_independent_byte_anchors() {
    let input = "| Name | Before | After |\r\n| --- | --- | --- |\r\n| ω | | changed **value** |\r\n\r\nTail";
    let doc = document(input, RenderMode::RenderedMarkdown);
    let cells = blocks(&doc);
    assert_eq!(cells.len(), 7);
    for (i, cell) in cells[..6].iter().enumerate() {
        assert_eq!(
            cell.kind,
            DocumentBlockKind::TableCell {
                columns: 3,
                header: i < 3
            }
        );
    }
    assert_eq!(cells[4].text, "");
    assert_eq!(cells[4].char_mappings, []);
    assert_eq!(cells[6].kind, DocumentBlockKind::Paragraph);
    let selected = doc.build_anchor(meta(), comparison(), 5, 0..13).unwrap();
    assert_eq!(selected.raw_source_slice, "changed **value");
    assert_eq!(selected.rendered_quote, "changed value");
    assert_eq!(
        doc.build_anchor(meta(), comparison(), 3, 0..1)
            .unwrap()
            .raw_source_slice,
        "ω"
    );
}

#[test]
fn repeated_text() {
    let doc = document("alpha beta alpha beta", RenderMode::RenderedMarkdown);
    let anchor = select(&doc, 11..21);
    assert_eq!(anchor.byte_range.start, 11);
    assert_eq!(anchor.raw_source_slice, "alpha beta");
}

#[test]
fn styling_context_and_debug_privacy() {
    let before = format!("{} private-before ", "界".repeat(30));
    let after = format!(" private-after {}", "界".repeat(30));
    let doc = document(
        &format!("{before}**éclair** _forêt_ `🦀`{after}"),
        RenderMode::RenderedMarkdown,
    );
    let start = before.chars().count();
    let anchor = select(&doc, start..start + 14);
    assert_eq!(anchor.rendered_quote, "éclair forêt 🦀");
    assert_eq!(anchor.raw_source_slice, "éclair** _forêt_ `🦀");
    assert!(anchor.context_before.ends_with("private-before **"));
    assert!(anchor.context_after.starts_with("` private-after"));
    assert!((62..=64).contains(&anchor.context_before.len()));
    assert!((62..=64).contains(&anchor.context_after.len()));
    let debug = format!("{anchor:#?}");
    assert_eq!(debug.matches("<redacted:").count(), 4);
    for private in ["private-before", "private-after", "éclair", "forêt", "🦀"] {
        assert!(!debug.contains(private));
    }
}

#[test]
fn tokens_are_atomic() {
    let doc = document(
        r"\* \\ &amp; &mdash; &#169; \*\* \\!",
        RenderMode::RenderedMarkdown,
    );
    assert_eq!(blocks(&doc)[0].text, "* \\ & — © ** \\!");
    for (i, token) in [
        (0, r"\*"),
        (2, r"\\"),
        (4, "&amp;"),
        (6, "&mdash;"),
        (8, "&#169;"),
        (10, r"\*"),
        (11, r"\*"),
        (13, r"\\"),
        (14, "!"),
    ] {
        let anchor = select(&doc, i..i + 1);
        assert_eq!(anchor.raw_source_slice, token);
        assert_eq!(anchor.byte_range.len(), token.len());
    }
    let code = document("```\n\\*\n```", RenderMode::RenderedMarkdown);
    assert_eq!(select(&code, 1..2).raw_source_slice, "*");
}

#[test]
fn folded_code_falls_back_to_plain() {
    let raw = "`foo\nbar`";
    let doc = document(raw, RenderMode::RenderedMarkdown);
    assert!(matches!(
        doc.build_anchor(meta(), comparison(), 0, 0..7),
        Err(AnchorResolutionError::AmbiguousSourceMapping {
            plain_source_fallback_available: true,
            ..
        })
    ));
    let plain = document(raw, RenderMode::PlainSource);
    assert_eq!(select(&plain, 1..4).raw_source_slice, "foo");
    assert_eq!(
        plain
            .build_anchor(meta(), comparison(), 1, 0..3)
            .unwrap()
            .raw_source_slice,
        "bar"
    );
    let anchor = plain
        .build_anchor_from_byte_range(meta(), comparison(), ByteRange::new(1, 8).unwrap())
        .unwrap();
    assert_eq!(anchor.raw_source_slice, "foo\nbar");
}

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(root)
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_DATE", "2020-01-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2020-01-01T00:00:00Z")
        .args([
            "-c",
            "core.autocrlf=false",
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().into()
}

fn commit(root: &Path) -> GitObjectId {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "fixture"]);
    GitObjectId::parse(git(root, &["rev-parse", "HEAD"])).unwrap()
}

fn fixture() -> (TempDir, GitObjectId, GitObjectId) {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main"]);
    fs::write(
        root.join("edit.md"),
        "first\nremoved\nmiddle\nold\nlast\nend\n",
    )
    .unwrap();
    fs::write(root.join("gone.md"), "gone\n").unwrap();
    fs::write(root.join("before.md"), "renamed\n").unwrap();
    let base = commit(root);
    fs::rename(root.join("before.md"), root.join("after.md")).unwrap();
    fs::remove_file(root.join("gone.md")).unwrap();
    fs::write(root.join("edit.md"), "first\nmiddle\nnew\nmore\nlast\n").unwrap();
    fs::write(root.join("added é.md"), "++ b/fake\néclair\n").unwrap();
    fs::write(root.join("binary"), [0, 1]).unwrap();
    fs::write(root.join("invalid"), [255, 254]).unwrap();
    let head = commit(root);
    fs::write(root.join("edit.md"), "uncommitted\n").unwrap();
    (dir, base, head)
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn visit(path: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        if path.is_dir() {
            for entry in fs::read_dir(path).unwrap() {
                visit(&entry.unwrap().path(), out);
            }
        } else {
            out.insert(
                path.to_owned(),
                Sha256::digest(fs::read(path).unwrap()).to_vec(),
            );
        }
    }
    let mut result = BTreeMap::new();
    visit(root, &mut result);
    result
}

fn loaded(reader: &GitReviewReader, file: &ChangedFile) -> ReviewDocument {
    let LoadedBlobContent::Utf8Text { blob_id, text } = reader.load_head_content(file).unwrap()
    else {
        panic!("expected text")
    };
    ReviewDocument::from_utf8(
        file.path.clone(),
        file.old_path.clone(),
        blob_id,
        text,
        &file.added_lines,
        &file.deletions,
        RenderMode::PlainSource,
    )
}

#[test]
fn committed_review_is_read_only() {
    let (dir, base, head) = fixture();
    let before = snapshot(dir.path());
    let reader = GitReviewReader::open(dir.path()).unwrap();
    let identity = reader.resolve_comparison(base.clone(), None, head).unwrap();
    assert_eq!(identity.merge_base, base);
    let files = reader.list_changed_files(&identity).unwrap();
    assert_eq!(files.len(), 6);
    assert!(files.windows(2).all(|w| w[0].path < w[1].path));
    let find = |name: &str| files.iter().find(|f| f.path.as_str() == name).unwrap();
    let renamed = find("after.md");
    assert_eq!(renamed.change_kind, FileChangeKind::Renamed);
    assert_eq!(renamed.old_path.as_ref().unwrap().as_str(), "before.md");
    let anchor = loaded(&reader, renamed)
        .build_anchor(meta(), identity, 0, 0..7)
        .unwrap();
    assert_eq!(anchor.old_path, renamed.old_path);
    let added = find("added é.md");
    assert_eq!(added.added_lines, [LineRange::new(1, 2).unwrap()]);
    assert!(
        blocks(&loaded(&reader, added))
            .iter()
            .all(DocumentBlock::has_added_chars)
    );
    let edit = find("edit.md");
    assert_eq!(edit.added_lines, [LineRange::new(3, 4).unwrap()]);
    assert_eq!(edit.deletions.len(), 3);
    for (indicator, (base_line, anchor_line)) in edit.deletions.iter().zip([(2, 1), (4, 2), (6, 5)])
    {
        assert_eq!(
            indicator.base_lines,
            LineRange::new(base_line, base_line).unwrap()
        );
        assert_eq!(indicator.head_anchor_line, anchor_line);
        assert_eq!(indicator.deleted_line_count, 1);
    }
    let doc = loaded(&reader, edit);
    let DocumentContentState::Anchorable {
        blocks,
        trailing_deletions,
        ..
    } = doc.state
    else {
        panic!("expected text")
    };
    assert_eq!(
        blocks
            .iter()
            .map(DocumentBlock::has_added_chars)
            .collect::<Vec<_>>(),
        [false, false, true, true, false]
    );
    assert_eq!(blocks[1].deletions_before, [edit.deletions[0]]);
    assert_eq!(blocks[2].deletions_before, [edit.deletions[1]]);
    assert_eq!(trailing_deletions, [edit.deletions[2]]);
    for (path, reason, byte_len) in [
        ("gone.md", NonAnchorableReason::DeletedOnHead, 0),
        ("binary", NonAnchorableReason::BinaryContent, 2),
        ("invalid", NonAnchorableReason::InvalidUtf8, 2),
    ] {
        let file = find(path);
        assert_eq!(
            reader.load_head_content(file).unwrap(),
            LoadedBlobContent::NonAnchorable {
                blob_id: file.head_blob_id.clone(),
                reason,
                byte_len
            }
        );
    }
    let missing = "f".repeat(40);
    assert!(matches!(
        reader.verify_commit(&GitObjectId::parse(&missing).unwrap()),
        Err(GitReviewError::MissingGitObject { .. })
    ));
    assert!(matches!(
        reader.read_blob_bytes(&BlobId::parse(&missing).unwrap()),
        Err(GitReviewError::MissingGitObject { .. })
    ));
    assert_eq!(snapshot(dir.path()), before);
}

#[test]
fn pinned_objects_ignore_replacements_worktree_filters_and_broken_index() {
    let (dir, base, head) = fixture();
    let root = dir.path();
    // A different commit and a broken index must not affect a pinned comparison.
    git(root, &["replace", head.as_str(), base.as_str()]);
    git(root, &["config", "core.useReplaceRefs", "true"]);
    git(
        root,
        &["config", "diff.test.textconv", "touch ran-converter"],
    );
    fs::write(root.join(".gitattributes"), "*.md diff=test\n").unwrap();
    fs::write(root.join(".git/index"), b"not an index").unwrap();
    let before = snapshot(root);
    let reader = GitReviewReader::open(root).unwrap();
    let comparison = reader.resolve_comparison(base.clone(), None, head).unwrap();
    assert_eq!(comparison.merge_base, base);
    let files = reader.list_changed_files(&comparison).unwrap();
    assert_eq!(files.len(), 6);
    let file = files.iter().find(|f| f.path.as_str() == "edit.md").unwrap();
    assert_eq!(file.added_lines, [LineRange::new(3, 4).unwrap()]);
    assert_eq!(snapshot(root), before);
}

#[test]
fn sha256_commit_and_linked_worktree_can_be_reviewed_from_a_child_directory() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    git(
        root,
        &["init", "-q", "--object-format=sha256", "-b", "main"],
    );
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(root.join("docs/test.txt"), "old\n").unwrap();
    let base = commit(root);
    fs::write(root.join("docs/test.txt"), "new\n").unwrap();
    let head = commit(root);
    assert_eq!(head.as_str().len(), 64);
    git(root, &["worktree", "add", "-q", "--detach", "other"]);
    let before = snapshot(root);
    let reader = GitReviewReader::open(&root.join("other/docs")).unwrap();
    assert_eq!(
        reader.repo_path(),
        root.join("other").canonicalize().unwrap()
    );
    let comparison = reader.resolve_comparison(base, None, head).unwrap();
    let files = reader.list_changed_files(&comparison).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path.as_str(), "docs/test.txt");
    assert_eq!(files[0].added_lines, [LineRange::new(1, 1).unwrap()]);
    assert_eq!(files[0].head_blob_id.as_ref().unwrap().as_str().len(), 64);
    assert_eq!(snapshot(root), before);
}

#[test]
fn rendered_breaks_images_and_line_projection() {
    let doc = ReviewDocument::from_utf8(
        RepoRelativePath::parse("file.md").unwrap(),
        None,
        BlobId::parse("b".repeat(40)).unwrap(),
        "one\ntwo  \nthree ![alt](https://example.invalid) <i>four</i>".into(),
        &[LineRange::new(2, 2).unwrap()],
        &[],
        RenderMode::RenderedMarkdown,
    );
    let block = &blocks(&doc)[0];
    assert_eq!(block.text, "one two\nthree  four");
    assert_eq!(select(&doc, 3..4).raw_source_slice, "\n");
    assert_eq!(select(&doc, 7..8).raw_source_slice, "  \n");
    assert_eq!(
        &block.added_char_mask[..9],
        &[false, false, false, false, true, true, true, true, false]
    );
}
