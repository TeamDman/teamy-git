use super::*;
use teamy_git::domain::DiffSide;
use teamy_git::domain::FileChangeKind;
use teamy_git::domain::PinnedEntryKind;

#[test]
fn browser_walks_pages_and_restores_the_search_after_a_preview() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let repo = root.join("book");
    fs::create_dir_all(repo.join("src/deep")).unwrap();
    init(&repo);
    for i in 0..105 {
        fs::write(
            repo.join(format!("src/deep/example{i:03}.rs")),
            format!("pub fn test_{i}() {{}}\n"),
        )
        .unwrap();
    }
    let base = commit(&repo);
    fs::write(repo.join("intro.md"), "# Added").unwrap();
    let head = commit(&repo);
    let _: ReviewOpenReport = json(
        root,
        &[
            "review",
            "open",
            "--repo",
            "book",
            "--session",
            "docs",
            "--base",
            &base,
            "--head",
            &head,
        ],
    );
    let (gui, win) = launch(root, "docs");
    let call = |command: &[&str]| {
        json::<LiveWindowSnapshot>(
            root,
            &[&["window"][..], command, &["--window", &win]].concat(),
        )
    };
    let initial = call(&["show"]);
    let first = call(&["browse"]).browser.unwrap();
    assert_eq!(first.selected_kind, Some(PinnedEntryKind::Directory));
    assert_eq!(first.match_count, 2);
    let sub = call(&["browse", "--pick", "1", "--if-revision", "1"])
        .browser
        .unwrap();
    assert_eq!(sub.directory.unwrap().as_str(), "src");
    let listed = call(&["browse", "--directory", "src", "--recursive"])
        .browser
        .unwrap();
    assert_eq!(listed.match_count, 105);
    assert_eq!(listed.visible_count, 100);
    let page = call(&["browse", "--page", "next"]).browser.unwrap();
    assert_eq!(page.visible_count, 5);
    assert_eq!(page.selected_number, Some(101));
    assert_eq!(
        page.selected_path.unwrap().as_str(),
        "src/deep/example100.rs"
    );
    let page_image = capture(root, &win, "page.png");
    for args in [
        &["--pick", "1", "--if-revision", "1"][..],
        &["--pick", "104", "--if-revision", "2"],
        &["--pick", "103"],
        &["--page", "next"],
        &["--resume", "--dismiss"],
        &["--parent", "--recursive"],
    ] {
        let full = [&["window", "browse", "--window", &win][..], args].concat();
        assert!(!run(root, &full).status.success(), "{args:?}");
    }
    let preview = call(&["browse", "--pick", "104", "--if-revision", "1"]);
    assert_eq!(
        preview.preview.unwrap().path.as_str(),
        "src/deep/example103.rs"
    );
    assert_eq!(preview.selected_file, initial.selected_file);
    assert_eq!(preview.state, initial.state);
    assert_ne!(page_image.sha256, capture(root, &win, "preview.png").sha256);
    let saved = call(&["browse", "--resume"]).browser.unwrap();
    assert_eq!(saved.selected_number, Some(104));
    let previous = call(&["browse", "--page", "previous"]).browser.unwrap();
    assert_eq!(previous, listed);
    let parent = call(&["browse", "--parent"]).browser.unwrap();
    assert_eq!(parent, first);
    let found = call(&["browse", "--query", "EXAMPLE078 deep"])
        .browser
        .unwrap();
    assert_eq!(found.match_count, 1);
    assert_eq!(call(&["browse", "--dismiss"]), initial);
    assert_eq!(call(&["browse", "--resume"]).browser.unwrap(), found);
    call(&["close"]);
    await_exit(gui, root, &win);
}

#[test]
fn browser_preserves_the_base_side_through_paging_renames_previews_and_reopening() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let repo = root.join("book");
    let src = repo.join("src");
    fs::create_dir_all(&src).unwrap();
    init(&repo);
    for i in 0..102 {
        fs::write(src.join(format!("test{i:03}.rs")), "// example").unwrap();
    }
    fs::write(src.join("Old.java"), "class Original {}").unwrap();
    fs::write(src.join("gone.txt"), "Deleted text").unwrap();
    let base = commit(&repo);
    fs::rename(src.join("Old.java"), src.join("New.java")).unwrap();
    fs::remove_file(src.join("gone.txt")).unwrap();
    let head = commit(&repo);
    let _: ReviewOpenReport = json(
        root,
        &[
            "review",
            "open",
            "--repo",
            "book",
            "--session",
            "docs",
            "--base",
            &base,
            "--head",
            &head,
        ],
    );
    let (gui, win) = launch(root, "docs");
    let call = |args: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], args, &["--window", &win]].concat())
    };
    let browser = |args: &[&str]| call(args).browser.unwrap();
    let initial = call(&["show"]);
    let old = browser(&["browse", "--side", "base", "--query", "Old.java"]);
    assert_eq!(old.selected_change, Some(FileChangeKind::Renamed));
    assert_eq!(old.side, DiffSide::Base);
    assert_eq!(old.commit.as_ref().unwrap().as_str(), base);
    assert_eq!(old.query, "Old.java");
    let open = call(&["browse", "--pick", "1", "--if-revision", "1"]);
    let preview = open.preview.unwrap();
    assert_eq!(preview.path.as_str(), "src/Old.java");
    assert_eq!(preview.side, DiffSide::Base);
    assert_eq!(preview.commit.as_str(), base);
    assert_eq!(browser(&["browse", "--resume"]), old);
    let new = browser(&["browse", "--query", "New.java"]);
    assert_eq!(new.selected_change, Some(FileChangeKind::Renamed));
    assert_eq!(new.side, DiffSide::Head);
    assert_eq!(new.commit.unwrap().as_str(), head);
    let deleted = browser(&["browse", "--side", "base", "--query", "gone"]);
    assert_eq!(deleted.selected_change, Some(FileChangeKind::Deleted));
    assert_eq!(browser(&["browse", "--query", "gone"]).match_count, 0);
    let preview = call(&[
        "preview",
        "--path",
        "src/gone.txt",
        "--side",
        "base",
        "--if-revision",
        "1",
    ]);
    assert_eq!(preview.state, initial.state);
    let direct = browser(&["browse", "--resume"]);
    assert_eq!(direct.side, DiffSide::Base);
    assert_eq!(direct.directory.as_ref().unwrap().as_str(), "src");
    let page = browser(&["browse", "--page", "next"]);
    assert_eq!(page.side, DiffSide::Base);
    assert_eq!(page.visible_count, 4);
    assert_eq!(browser(&["browse", "--page", "previous"]), direct);
    let top = browser(&["browse", "--parent"]);
    assert_eq!(top.side, DiffSide::Base);
    assert!(top.directory.is_none());
    assert_eq!(
        browser(&["browse", "--pick", "1", "--if-revision", "1"]),
        direct
    );
    assert!(
        !run(
            root,
            &[
                "window", "browse", "--window", &win, "--side", "head", "--resume"
            ]
        )
        .status
        .success()
    );
    assert_eq!(call(&["browse", "--dismiss"]), initial);
    call(&["close"]);
    await_exit(gui, root, &win);
}
