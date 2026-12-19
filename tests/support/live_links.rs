use super::*;

fn article(root: &Path) {
    let docs = root.join("docs");
    fs::create_dir(&docs).unwrap();
    init(&docs);
    fs::write(
        docs.join("lib.rs"),
        "fn main() {\n    println!(\"pinned code\");\n}\n",
    )
    .unwrap();
    let base = commit(&docs);
    let links = format!(
        "# Intro\n\n[Changed page](b.md#end)\n\n[Example code](https://github.com/org/name/blob/{base}/lib.rs#L2)\n\n[External address](https://example.org/private)\n\n[Inline](#second)\n\n"
    );
    let paragraphs = "First body paragraph\n\n".repeat(65);
    fs::write(
        docs.join("a.md"),
        format!("{links}{paragraphs}## Second\n\nEnd of article."),
    )
    .unwrap();
    fs::write(
        docs.join("b.md"),
        format!("# Another file\n\n{paragraphs}## End\n\nText"),
    )
    .unwrap();
    let head = commit(&docs);
    let _: ReviewOpenReport = json(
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
            "book",
        ],
    );
}

#[test]
fn links_preserve_review_identity_and_history_across_reference_previews() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    article(root);
    let (gui, win) = launch(root, "book");
    let call = |command: &[&str]| {
        json::<LiveWindowSnapshot>(
            root,
            &[&["window"][..], command, &["--window", &win]].concat(),
        )
    };
    let initial = call(&["show"]);
    let nav = initial.markdown.as_ref().unwrap();
    assert_eq!((nav.link_count, nav.heading_count), (4, 2));
    let query = call(&["links", "--query", "example lib.rs"]);
    let picker = query.markdown.unwrap().picker.unwrap();
    assert_eq!((picker.match_count, picker.selected_number), (1, Some(2)));
    let pick = capture(root, &win, "pick.png");
    let preview = call(&["links", "--link", "2", "--if-revision", "1"]);
    let file = preview.preview.as_ref().unwrap();
    assert_eq!(file.path.as_str(), "lib.rs");
    assert_eq!(file.focus.unwrap().start_line, 2);
    assert_eq!(file.line_count, 3);
    assert_eq!(initial.selected_file, preview.selected_file);
    assert_eq!(initial.open_tabs, preview.open_tabs);
    assert_eq!(initial.state, preview.state);
    let snapshot = facet_json::to_string(&preview).unwrap();
    for secret in [
        "Example code",
        "pinned code",
        "example.org",
        "example lib.rs",
    ] {
        assert!(!snapshot.contains(secret));
    }
    assert_ne!(pick.sha256, capture(root, &win, "code.png").sha256);
    let address = call(&["links", "--link", "3", "--if-revision", "1"]);
    assert!(address.markdown.unwrap().picker.unwrap().inspecting_address);
    assert_eq!(call(&["links", "--dismiss"]), initial);
    let headings = call(&["links", "--headings", "--query", "second"]);
    assert_eq!(
        headings.markdown.unwrap().picker.unwrap().selected_number,
        Some(2)
    );
    let jump = call(&["links", "--heading", "2", "--if-revision", "1"]);
    assert_eq!(jump.markdown.unwrap().heading, Some(2));
    assert_eq!(jump.back_count, 1);
    let bottom = capture(root, &win, "section.png");
    let next = call(&["links", "--link", "1", "--if-revision", "1"]);
    assert_eq!(next.selected_file.unwrap().as_str(), "b.md");
    assert_eq!(next.markdown.unwrap().heading, Some(2));
    assert!(next.preview.is_none());
    assert_eq!(next.back_count, 2);
    let args = [
        "window",
        "links",
        "--window",
        &win,
        "--heading",
        "1",
        "--if-revision",
        "1",
    ];
    assert!(!run(root, &args).status.success());
    let back = call(&["navigate", "--direction", "back", "--if-revision", "2"]);
    assert_eq!(back.selected_file, initial.selected_file);
    assert_eq!(back.markdown.unwrap().heading, Some(2));
    let top = call(&["navigate", "--direction", "back", "--if-revision", "3"]);
    assert_eq!(top.markdown.unwrap().heading, None);
    assert_ne!(bottom.sha256, capture(root, &win, "top.png").sha256);
    let again = call(&["links", "--link", "4", "--if-revision", "4"]);
    assert_eq!(again.markdown.unwrap().heading, Some(2));
    call(&["close"]);
    await_exit(gui, root, &win);
}
