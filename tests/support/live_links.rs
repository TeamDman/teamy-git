use super::*;
use teamy_git::domain::DiffSide;
use teamy_git::domain::RenderMode;
use teamy_git::domain::WordWrap;

fn article(root: &Path) {
    article_with_extra(root, "");
}

fn article_with_extra(root: &Path, extra: &str) {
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
        format!("{links}{extra}{paragraphs}## Second\n\nEnd of article."),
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

#[test]
fn tabs_retain_open_locations_but_forget_closed_files() {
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
    call(&[
        "render-mode",
        "set",
        "--mode",
        "split-markdown",
        "--if-revision",
        "1",
    ]);
    let article = call(&["links", "--heading", "2", "--if-revision", "2"]);
    let select = |path: &str, revision: &str| {
        call(&["select-file", "--path", path, "--if-revision", revision])
    };
    let fresh = select("b.md", "2");
    let jumped = call(&["jump", "--line", "15", "--column", "3"]);
    let tab = |action: &str, revision: &str| {
        call(&["tab", "--action", action, "--if-revision", revision])
    };
    let previous = tab("previous", "3");
    assert_eq!(previous.markdown, article.markdown);
    assert_eq!(previous.source_position, article.source_position);
    let next = tab("next", "4");
    assert_eq!(next.source_position, jumped.source_position);
    let back = call(&["navigate", "--direction", "back", "--if-revision", "5"]);
    assert_eq!(back.source_position, article.source_position);
    assert_eq!(back.forward_count, 1);
    let closed = call(&[
        "tab",
        "--action",
        "close",
        "--path",
        "b.md",
        "--if-revision",
        "6",
    ]);
    assert_eq!(closed.source_position, article.source_position);
    let opened = select("b.md", "7");
    assert_eq!(opened.source_position, fresh.source_position);
    call(&["jump", "--line", "111", "--column", "5"]);
    let after_close = tab("close", "8");
    assert_eq!(after_close.markdown, article.markdown);
    assert_eq!(select("b.md", "9").source_position, fresh.source_position);
    call(&["close"]);
    await_exit(gui, root, &win);
}

#[test]
fn split_markdown_keeps_both_navigation_surfaces_and_a_single_revision() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    article(root);
    let mode = RenderMode::SplitMarkdown;
    let saved: ViewShowReport = json(
        root,
        &[
            "view",
            "render-mode",
            "set",
            "--mode",
            "split-markdown",
            "--session",
            "book",
            "--if-revision",
            "1",
        ],
    );
    assert_eq!(saved.render_mode, mode);
    let (gui, win) = launch(root, "book");
    let call = |command: &[&str]| {
        json::<LiveWindowSnapshot>(
            root,
            &[&["window"][..], command, &["--window", &win]].concat(),
        )
    };
    let initial = call(&["show"]);
    assert_eq!(initial.render_mode, Some(mode));
    assert_eq!(initial.markdown.unwrap().link_count, 4);
    assert!(initial.source_position.is_some());
    let start = capture(root, &win, "start.png");
    let second = call(&["links", "--heading", "2", "--if-revision", "2"]);
    assert_eq!(second.markdown.unwrap().heading, Some(2));
    assert_eq!(second.source_position.unwrap().head_line, Some(141));
    assert_ne!(start.sha256, capture(root, &win, "heading.png").sha256);
    let found = call(&["find", "--text", "example.org/private"]);
    assert_eq!(found.find.unwrap().match_count, 1);
    assert_eq!(found.source_position.unwrap().head_line, Some(7));
    assert_eq!(found.markdown.unwrap().heading, None);
    let source = call(&["links", "--source", "2", "--if-revision", "2"]);
    assert_eq!(source.render_mode, Some(mode));
    assert_eq!(source.source_position.unwrap().head_line, Some(5));
    assert!(source.markdown.is_some());
    let target = call(&["links", "--link", "1", "--if-revision", "3"]);
    assert_eq!(target.render_mode, Some(mode));
    assert_eq!(target.selected_file.unwrap().as_str(), "b.md");
    assert_eq!(target.source_position.unwrap().head_line, Some(133));
    assert_eq!(target.markdown.unwrap().heading, Some(2));
    let back = call(&["navigate", "--direction", "back", "--if-revision", "4"]);
    assert_eq!(back.render_mode, Some(mode));
    assert_eq!(back.selected_file, initial.selected_file);
    assert_eq!(back.source_position, source.source_position);
    call(&["resize", "--width", "760", "--height", "460"]);
    call(&[
        "preview",
        "--path",
        "b.md",
        "--line",
        "133",
        "--if-revision",
        "5",
    ]);
    let viewer = call(&["preview", "--mode", "split-markdown"]);
    assert_eq!(viewer.preview.unwrap().mode, mode);
    assert_eq!(call(&["preview", "--reveal"]).preview.unwrap().mode, mode);
    let small = capture(root, &win, "small.png");
    assert_ne!(start.sha256, small.sha256);
    call(&["preview", "--dismiss"]);
    for (name, revision) in [("plain-source", "5"), ("split-markdown", "6")] {
        call(&[
            "render-mode",
            "set",
            "--mode",
            name,
            "--if-revision",
            revision,
        ]);
    }
    let final_state = call(&["show"]);
    assert!(final_state.markdown.is_some());
    assert_eq!(final_state.render_mode, Some(mode));
    call(&["close"]);
    await_exit(gui, root, &win);
}

#[test]
fn resuming_a_citation_and_jumping_to_a_link_use_the_original_position() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let prefix = "café 🌱 [one](b.md) then ";
    article_with_extra(root, &format!("{prefix}[second](missing.md)\n"));
    let (gui, win) = launch(root, "book");
    let call = |command: &[&str]| {
        json::<LiveWindowSnapshot>(
            root,
            &[&["window"][..], command, &["--window", &win]].concat(),
        )
    };
    let query = call(&["links", "--status", "verified", "--query", "example"]);
    let preview = call(&["links", "--link", "2", "--if-revision", "1"]);
    assert_eq!(preview.preview.unwrap().link, Some(2));
    let resumed = call(&["links", "--resume"]);
    assert_eq!(resumed, query);
    let web = call(&["links", "--status", "unchecked"]);
    let _ = call(&["links", "--link", "3", "--if-revision", "1"]);
    assert_eq!(call(&["links", "--resume"]), web);
    let bad = call(&["links", "--status", "problems"]);
    assert_eq!(
        bad.markdown.unwrap().picker.unwrap().selected_number,
        Some(6)
    );
    for args in [
        &["--source", "6"][..],
        &["--source", "6", "--if-revision", "2"],
        &["--source", "7", "--if-revision", "1"],
        &["--source", "6", "--link", "1", "--if-revision", "1"],
        &["--resume", "--check"],
        &["--resume"],
    ] {
        assert!(
            !run(
                root,
                &[&["window", "links", "--window", &win][..], args].concat()
            )
            .status
            .success()
        );
    }
    let source = call(&["links", "--source", "6", "--if-revision", "1"]);
    let position = source.source_position.unwrap();
    assert_eq!(position.head_line, Some(11));
    assert_eq!(position.column, Some(prefix.chars().count() + 1));
    assert_eq!(source.render_mode, Some(RenderMode::PlainSource));
    assert!(source.markdown.is_none());
    assert_eq!(source.back_count, 1);
    let back = call(&["navigate", "--direction", "back", "--if-revision", "2"]);
    assert_eq!(back.render_mode, Some(RenderMode::RenderedMarkdown));
    assert_eq!(back.markdown.unwrap().link_count, 6);
    call(&["close"]);
    await_exit(gui, root, &win);
}

#[test]
fn changing_the_document_dismisses_its_link_list_and_preview() {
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
    assert_eq!(
        call(&["links", "--query", "code"])
            .markdown
            .unwrap()
            .picker
            .unwrap()
            .selected_number,
        Some(2)
    );
    let replacement = call(&["select-file", "--path", "b.md", "--if-revision", "1"]);
    let markdown = replacement.markdown.unwrap();
    assert_eq!(markdown.link_count, 0);
    assert!(
        markdown.picker.is_none(),
        "file switch retained results for the previous file"
    );
    assert!(
        call(&["preview", "--path", "lib.rs", "--if-revision", "2"])
            .preview
            .is_some()
    );
    let _: ViewShowReport = json(
        root,
        &[
            "view",
            "select-file",
            "--session",
            "book",
            "--path",
            "a.md",
            "--if-revision",
            "2",
        ],
    );
    let restored = call(&["reload"]);
    assert_eq!(restored.selected_file.unwrap().as_str(), "a.md");
    assert!(
        restored.preview.is_none(),
        "reload retained a preview over the new file"
    );
    let inspect = call(&["links", "--link", "3", "--if-revision", "3"]);
    assert!(inspect.markdown.unwrap().picker.unwrap().inspecting_address);
    let _: ViewShowReport = json(
        root,
        &[
            "view",
            "select-file",
            "--session",
            "book",
            "--path",
            "b.md",
            "--if-revision",
            "3",
        ],
    );
    let changed = call(&["reload"]);
    assert!(changed.markdown.unwrap().picker.is_none());
    call(&["close"]);
    await_exit(gui, root, &win);
}

#[test]
fn direct_file_previews_render_and_reveal_in_place() {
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
    let direct = call(&["preview", "--path", "b.md", "--if-revision", "1"]);
    assert_eq!(direct.preview.unwrap().mode, RenderMode::RenderedMarkdown);
    let rendered = capture(root, &win, "read.png");
    let raw = call(&["preview", "--mode", "plain-source"]);
    assert_eq!(raw.preview.unwrap().mode, RenderMode::PlainSource);
    assert_ne!(rendered.sha256, capture(root, &win, "source.png").sha256);
    let focus = call(&[
        "preview",
        "--path",
        "b.md",
        "--line",
        "5",
        "--end-line",
        "9",
        "--if-revision",
        "1",
    ]);
    let reference = focus.preview.as_ref().unwrap();
    assert_eq!(reference.focus.unwrap().end_line, 9);
    assert_eq!(reference.wrap, WordWrap::Auto);
    let unwrapped = call(&["preview", "--wrap", "off"]);
    assert_eq!(unwrapped.preview.as_ref().unwrap().wrap, WordWrap::Off);
    assert_eq!(unwrapped.state, initial.state);
    assert_eq!(call(&["preview", "--reveal"]), unwrapped);
    assert_eq!(call(&["preview", "--wrap", "auto"]), focus);
    let md = call(&["preview", "--mode", "rendered-markdown"]);
    assert_eq!(md.preview.unwrap().mode, RenderMode::RenderedMarkdown);
    let jumped = call(&["preview", "--line", "121", "--end-line", "125"]);
    let target = jumped.preview.as_ref().unwrap();
    assert_eq!(target.mode, RenderMode::PlainSource);
    assert_eq!(target.focus.unwrap().start_line, 121);
    assert_eq!(target.focus.unwrap().end_line, 125);
    assert_eq!(target.citation, reference.focus);
    assert_eq!(jumped.state, initial.state);
    assert_eq!(call(&["preview", "--reveal"]), focus);
    assert_eq!(call(&["preview", "--dismiss"]), initial);
    let code = call(&["preview", "--path", "lib.rs", "--if-revision", "1"]);
    assert_eq!(code.preview.as_ref().unwrap().mode, RenderMode::PlainSource);
    assert_eq!(code.preview.unwrap().wrap, WordWrap::Auto);
    let wrapped = call(&["preview", "--wrap", "on"]);
    assert_eq!(wrapped.preview.unwrap().wrap, WordWrap::On);
    for args in [
        &["--mode", "rendered-markdown"][..],
        &["--reveal"],
        &["--path", "lib.rs", "--if-revision", "2"],
        &["--line", "0"],
        &["--line", "4"],
        &["--line", "2", "--end-line", "1"],
        &["--line", "1", "--mode", "plain-source"],
        &["--wrap", "on", "--dismiss"],
    ] {
        assert!(
            !run(
                root,
                &[&["window", "preview", "--window", &win][..], args].concat()
            )
            .status
            .success()
        );
    }
    let target = call(&["preview", "--line", "2"]);
    assert_eq!(target.preview.as_ref().unwrap().citation, None);
    assert_eq!(call(&["preview", "--reveal"]), target);
    assert_eq!(call(&["preview", "--dismiss"]), initial);
    call(&["close"]);
    await_exit(gui, root, &win);
}

#[test]
fn check_links_shows_counts_and_keeps_destination_text_out_of_status() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    article_with_extra(
        root,
        "[Typo](b.md#broken) [Secret](absent.md) [Lines](lib.rs#L7-L9)\n\n",
    );
    let (gui, win) = launch(root, "book");
    let call = |command: &[&str]| {
        json::<LiveWindowSnapshot>(
            root,
            &[&["window"][..], command, &["--window", &win]].concat(),
        )
    };
    let initial = call(&["show"]);
    let checked = call(&["links", "--check", "--repo", "docs"]);
    assert_eq!(initial.state, checked.state);
    let links = checked.markdown.unwrap().picker.unwrap();
    assert_eq!(links.match_count, 7);
    let v = links.validation.unwrap();
    assert_eq!((v.verified, v.problems, v.unchecked), (3, 3, 1));
    assert_eq!(v.filter, LinkFilter::All);
    assert_eq!(v.selected_status, Some(LinkStatus::Verified));
    let issues = call(&["links", "--status", "problems"]);
    let list = issues.markdown.unwrap().picker.unwrap();
    assert_eq!(list.match_count, 3);
    assert_eq!(list.selected_number, Some(5));
    let v = list.validation.unwrap();
    assert_eq!(v.filter, LinkFilter::Problems);
    assert_eq!(v.selected_status, Some(LinkStatus::UnresolvedFragment));
    let _ = capture(root, &win, "problems.png");
    let filtered = call(&["links", "--status", "problems", "--query", "secret"]);
    let metadata = facet_json::to_string(&filtered).unwrap().to_lowercase();
    for term in ["secret", "absent.md", "broken", "example.org"] {
        assert!(!metadata.contains(term));
    }
    let list = filtered.markdown.unwrap().picker.unwrap();
    assert_eq!((list.match_count, list.selected_number), (1, Some(6)));
    assert_eq!(
        list.validation.unwrap().selected_status,
        Some(LinkStatus::MissingFile)
    );
    let web = call(&["links", "--status", "unchecked"]);
    assert_eq!(
        web.markdown.unwrap().picker.unwrap().selected_number,
        Some(3)
    );
    let inspection = call(&["links", "--link", "3", "--if-revision", "1"]);
    let inspected = inspection.markdown.unwrap().picker.unwrap();
    assert!(inspected.inspecting_address);
    assert_eq!(inspected.validation.unwrap().filter, LinkFilter::Unchecked);
    for args in [
        &["--headings", "--check"][..],
        &["--status", "verified", "--dismiss"],
        &["--link", "1", "--if-revision", "1", "--check"],
        &["--check", "--repo", "missing"],
    ] {
        assert!(
            !run(
                root,
                &[&["window", "links", "--window", &win][..], args].concat()
            )
            .status
            .success()
        );
    }
    assert_eq!(call(&["links", "--dismiss"]), initial);
    call(&["close"]);
    await_exit(gui, root, &win);
}

#[test]
fn base_preview_supports_deleted_markdown_and_leaves_the_review_untouched() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let repo = root.join("docs");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    let original = "gone.md";
    let path = repo.join(original);
    fs::write(&path, "# Before\r\n\r\nA deleted [page](other.md).\r\n").unwrap();
    let base = commit(&repo);
    fs::remove_file(&path).unwrap();
    fs::write(repo.join("other.md"), "# New").unwrap();
    let head = commit(&repo);
    let _: ReviewOpenReport = json(
        root,
        &[
            "review",
            "open",
            "--repo",
            "docs",
            "--session",
            "book",
            "--base",
            &base,
            "--head",
            &head,
        ],
    );
    fs::write(&path, "# Untracked").unwrap();
    let before = snapshot(&repo);
    let (gui, win) = launch(root, "book");
    let call = |args: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], args, &["--window", &win]].concat())
    };
    let initial = call(&["show"]);
    let target = call(&[
        "preview",
        "--side",
        "base",
        "--path",
        original,
        "--if-revision",
        "1",
        "--line",
        "3",
    ]);
    let preview = target.preview.unwrap();
    assert_eq!(preview.side, DiffSide::Base);
    assert_eq!(preview.commit.as_str(), base);
    assert_eq!(preview.focus.unwrap().start_line, 3);
    let image = capture(root, &win, "old-source.png");
    let split = call(&["preview", "--mode", "split-markdown"]);
    assert_eq!(split.state, initial.state);
    assert_eq!(split.open_tabs, initial.open_tabs);
    assert_eq!(split.preview.unwrap().side, DiffSide::Base);
    assert_ne!(image.sha256, capture(root, &win, "old-split.png").sha256);
    for args in [
        &["--side", "base", "--line", "1"][..],
        &["--path", original, "--if-revision", "1"],
        &["--path", original, "--side", "base", "--if-revision", "99"],
    ] {
        assert!(
            !run(
                root,
                &[&["window", "preview", "--window", &win][..], args].concat()
            )
            .status
            .success()
        );
    }
    assert_eq!(call(&["show"]).preview.unwrap().side, DiffSide::Base);
    assert_eq!(call(&["preview", "--dismiss"]), initial);
    call(&["close"]);
    await_exit(gui, root, &win);
    assert_eq!(before, snapshot(&repo));
}
