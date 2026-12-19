use super::*;
const OLD: &str = "origin #é.md";
const NEW: &str = "topic (new).md";

fn fixture(root: &Path, remote: &str) -> ReviewOpenReport {
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    fs::write(
        repo.join(OLD),
        format!("{CONTEXT}\r\n{QUOTE}\r\nsecond\r\nend"),
    )
    .unwrap();
    let merge = commit(&repo);
    fs::write(repo.join("other.txt"), "added").unwrap();
    let base = commit(&repo);
    fs::rename(repo.join(OLD), repo.join(NEW)).unwrap();
    let head = commit(&repo);
    let opened: ReviewOpenReport = json(
        root,
        &[
            "review",
            "open",
            "--repo",
            "repo",
            "--base",
            &base,
            "--head",
            &head,
            "--merge-base",
            &merge,
            "--remote-url",
            remote,
            "--pr",
            "4",
        ],
        None,
    );
    let id = opened.session_id.as_str();
    let files: FilesListReport = json(root, &["files", "list", "--session", id], None);
    let file = files.files.iter().find(|f| f.path.as_str() == NEW).unwrap();
    assert_eq!(file.old_path.as_ref().unwrap().as_str(), OLD);
    let blob = file.base_blob_id.as_ref().unwrap().as_str();
    let start = (CONTEXT.len() + 2).to_string();
    let end = (CONTEXT.len() + 2 + QUOTE.len() + 2 + 8).to_string();
    for (side, revision, body) in [("head", "1", BODY), ("base", "2", EDIT)] {
        let _: DraftCreateReport = json(
            root,
            &[
                "draft",
                "create",
                "--session",
                id,
                "--side",
                side,
                "--path",
                NEW,
                "--blob-id",
                blob,
                "--byte-start",
                &start,
                "--byte-end",
                &end,
                "--body-stdin",
                "--if-revision",
                revision,
            ],
            Some(body),
        );
    }
    opened
}

#[test]
fn explicit_export_links_verified_sides_and_never_overwrites_files() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let opened = fixture(root, "git@github.com:example/docs.git");
    let id = opened.session_id.as_str();
    let initial = snapshot(&root.join("home"));
    let repo = snapshot(&root.join("repo"));
    let command = ["draft", "export", "--session", id];
    let report: DraftExportReport = json(root, &command, None);
    let text = &report.markdown;
    assert!(text.contains("https://github.com/example/docs/pull/4"));
    assert!(text.contains(&format!(
        "/blob/{}/origin%20%23%C3%A9.md#L2-L3",
        opened.comparison.merge_base
    )));
    assert!(text.contains(&format!(
        "/blob/{}/topic%20%28new%29.md#L2-L3",
        opened.comparison.head
    )));
    assert!(text.contains("Base L2–3") && text.contains("Head L2–3"));
    assert!(text.find(EDIT.trim()).unwrap() < text.find(BODY.trim()).unwrap());
    assert_eq!(
        (
            report.draft_count,
            report.exported_count,
            report.stale_count
        ),
        (2, 2, 0)
    );
    assert!(!text.contains(QUOTE) && !text.contains(CONTEXT));
    let quotes = [&command[..], &["--include-quotes", "--if-revision", "3"]].concat();
    let with: DraftExportReport = json(root, &quotes, None);
    let debug = format!("{with:?}");
    assert!(with.markdown.contains(&format!("{QUOTE}\nsecond\n")));
    assert!(!with.markdown.contains(CONTEXT));
    assert!(!debug.contains(QUOTE) && !debug.contains(EDIT.trim()));
    let output = cli(root)
        .args(["--output-format", "text"])
        .args(&quotes)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, with.markdown.as_bytes());
    let out = ["--out", "notes.md"];
    let stale = [&command[..], &["--if-revision", "2"], &out].concat();
    reject(root, &stale, None, "expected revision");
    assert!(!root.join("notes.md").exists());
    let save = [quotes.as_slice(), &out].concat();
    let receipt = run(root, &save, None);
    assert!(receipt.status.success());
    let receipt = String::from_utf8(receipt.stdout).unwrap();
    assert!(receipt.contains("notes.md"));
    assert!(!receipt.contains("markdown"));
    assert_eq!(
        fs::read_to_string(root.join("notes.md")).unwrap(),
        with.markdown
    );
    reject(
        root,
        &[&command[..], &out].concat(),
        None,
        "Choose a new file",
    );
    assert_eq!(
        fs::read_to_string(root.join("notes.md")).unwrap(),
        with.markdown
    );
    assert_eq!(snapshot(&root.join("home")), initial);
    assert_eq!(snapshot(&root.join("repo")), repo);
}

#[test]
fn stale_comments_are_only_exported_explicitly_without_claiming_current_lines() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let opened = fixture(
        root,
        "https://user:do-not-print@github.com/example/docs.git",
    );
    let id = opened.session_id.as_str();
    let _: SessionShowReport = json(
        root,
        &[
            "session",
            "update-comparison",
            "--session",
            id,
            "--base",
            opened.comparison.base.as_str(),
            "--head",
            opened.comparison.head.as_str(),
            "--if-revision",
            "3",
        ],
        None,
    );
    let command = ["draft", "export", "--session", id];
    let omitted: DraftExportReport = json(root, &command, None);
    assert_eq!((omitted.exported_count, omitted.stale_count), (0, 2));
    assert!(omitted.markdown.contains("2 stale comments omitted"));
    assert!(!omitted.markdown.contains(BODY.trim()));
    assert!(!omitted.markdown.contains("do-not-print"));
    let all: DraftExportReport = json(root, &[&command[..], &["--include-stale"]].concat(), None);
    assert_eq!(all.exported_count, 2);
    assert!(all.markdown.contains("Earlier or unverified comments"));
    assert!(all.markdown.contains(BODY.trim()));
    assert!(all.markdown.contains("bytes "));
    for private in [
        "do-not-print",
        "/blob/",
        CONTEXT,
        QUOTE,
        "https://",
        root.to_str().unwrap(),
    ] {
        assert!(!all.markdown.contains(private));
    }
}
