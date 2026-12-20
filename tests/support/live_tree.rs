use super::*;
use teamy_git::domain::ExplorerLayout;

fn fixture(root: &Path) {
    fs::create_dir(root.join("old")).unwrap();
    for path in [
        "a.md",
        "dir/a/A.java",
        "dir/b/deep/B.java",
        "dir/b/deep/C.java",
    ] {
        let out = root.join("new").join(path);
        fs::create_dir_all(out.parent().unwrap()).unwrap();
        fs::write(out, path).unwrap();
    }
    let _: ReviewOpenReport = json(
        root,
        &[
            "review",
            "folders",
            "--base",
            "old",
            "--head",
            "new",
            "--session",
            "tree",
        ],
    );
}

#[test]
fn saved_tree_tracks_selection_and_survives_live_filter_and_reload() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    fixture(root);
    let (gui, win) = launch(root, "tree");
    let args = [
        "window",
        "explorer",
        "set",
        "--window",
        &win,
        "--if-revision",
    ];
    let explorer = |extra: &[&str]| json::<LiveWindowSnapshot>(root, &[&args[..], extra].concat());
    let tree = || json::<FilesTreeReport>(root, &["files", "tree", "--session", "tree"]);
    let closed = explorer(&["1", "--collapse-all"]);
    assert_eq!(closed.explorer_layout, Some(ExplorerLayout::Tree));
    assert_eq!(closed.visible_tree_rows, Some(2));
    assert_eq!(tree().visible_rows, 2);
    for extra in [["1", "--expand", "dir"], ["2", "--expand", "dir/missing"]] {
        assert!(!run(root, &[&args[..], &extra].concat()).status.success());
    }
    let expanded = explorer(&["2", "--expand", "dir/a"]);
    assert_eq!(expanded.visible_tree_rows, Some(5));
    let first = capture(root, &win, "expanded.png");
    let select: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "select-file",
            "--window",
            &win,
            "--path",
            "dir/b/deep/B.java",
            "--if-revision",
            "3",
        ],
    );
    assert_eq!(select.visible_tree_rows, Some(7));
    assert_eq!(tree().visible_rows, 7);
    assert_ne!(first.sha256, capture(root, &win, "selected.png").sha256);
    let filtered: LiveWindowSnapshot = json(
        root,
        &["window", "filter", "--window", &win, "--query", "A.java"],
    );
    assert_eq!(filtered.matching_files, 1);
    assert_eq!(filtered.visible_tree_rows, None);
    assert_eq!(filtered.expanded_dirs, select.expanded_dirs);
    let hidden = explorer(&["4", "--collapse", "dir/b"]);
    assert_eq!(hidden.visible_tree_rows, None);
    assert_eq!(tree().visible_rows, 5);
    let visible = explorer(&["5", "--reveal"]);
    assert_eq!(visible.selected_file, select.selected_file);
    assert_eq!(visible.matching_files, 4);
    assert_eq!(visible.visible_tree_rows, Some(7));
    assert_eq!(visible.expanded_dirs, select.expanded_dirs);
    let saved: ViewShowReport = json(
        root,
        &[
            "view",
            "explorer",
            "set",
            "--session",
            "tree",
            "--if-revision",
            "6",
            "--layout",
            "list",
        ],
    );
    let reloaded: LiveWindowSnapshot = json(root, &["window", "reload", "--window", &win]);
    assert_eq!(
        reloaded.state.review().unwrap().view_revision,
        saved.view_revision
    );
    assert_eq!(reloaded.explorer_layout, Some(ExplorerLayout::List));
    assert_eq!(reloaded.visible_tree_rows, None);
    let back = explorer(&["7", "--layout", "tree"]);
    assert_eq!(back.expanded_dirs, select.expanded_dirs);
    assert_eq!(back.visible_tree_rows, Some(7));
    let _: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    await_exit(gui, root, &win);
}

#[test]
fn saved_explorer_pages_follow_layout_and_expansion_without_writing() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    fixture(root);
    let base = ["view", "explorer", "rows", "--session", "tree"];
    let rows = |extra: &[&str]| json::<ExplorerRowsReport>(root, &[&base[..], extra].concat());
    let list = rows(&[]);
    assert_eq!(list.layout, ExplorerLayout::List);
    assert_eq!(list.total_rows, 4);
    assert_eq!(list.range_rows, 4);
    assert_eq!(list.rows[0].icon, ExplorerIcon::Added);
    assert!(list.rows.iter().all(|r| r.item.depth == 0 && !r.focused));
    let viewport = rows(&["--range", "viewport"]);
    assert_eq!(viewport.viewport_status, ViewportStatus::NoWindow);
    assert_eq!(viewport.rows, []);
    for bad_limit in ["0", "1001"] {
        assert!(
            !run(root, &[&base[..], &["--limit", bad_limit]].concat())
                .status
                .success()
        );
    }
    let change = |extra: &[&str]| {
        json::<ViewShowReport>(
            root,
            &[
                &[
                    "view",
                    "explorer",
                    "set",
                    "--session",
                    "tree",
                    "--if-revision",
                ][..],
                extra,
            ]
            .concat(),
        )
    };
    let saved = change(&["1", "--expand", "dir/a"]);
    let all = rows(&[]);
    assert_eq!(all.view_revision, saved.view_revision);
    assert_eq!(all.layout, ExplorerLayout::Tree);
    assert_eq!(all.rows.len(), 5);
    let page = rows(&["--offset", "3", "--limit", "2"]);
    assert_eq!(page.rows, all.rows[3..]);
    assert_eq!(page.rows[0].number, 4);
    assert_eq!(page.rows[0].item.label, "A.java");
    assert_eq!(page.rows[0].item.depth, 2);
    assert_eq!(page.rows[1].item.label, "b/deep");
    assert_eq!(page.rows[1].icon, ExplorerIcon::FolderClosed);
    assert_eq!(page.rows[1].item.file_count, 2);
    assert_eq!(rows(&["--offset", &usize::MAX.to_string()]).rows, []);
    let hidden = change(&["2", "--visibility", "hide"]);
    let while_hidden = rows(&[]);
    assert_eq!(while_hidden.view_revision, hidden.view_revision);
    assert_eq!(while_hidden.viewport_status, ViewportStatus::Hidden);
    assert_eq!(while_hidden.rows, all.rows);
}

fn read_rows(root: &Path, win: &str, extra: &[&str]) -> ExplorerRowsReport {
    json(
        root,
        &[&["window", "explorer", "rows", "--window", win][..], extra].concat(),
    )
}

#[test]
fn live_rows_distinguish_expanded_tree_filtered_list_hidden_and_empty() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    fixture(root);
    let (gui, win) = launch(root, "tree");
    let viewport = || read_rows(root, &win, &["--range", "viewport"]);
    let explorer = |extra: &[&str]| {
        json::<LiveWindowSnapshot>(
            root,
            &[
                &[
                    "window",
                    "explorer",
                    "set",
                    "--window",
                    &win,
                    "--if-revision",
                ][..],
                extra,
            ]
            .concat(),
        )
    };
    let filter = |query: &str| {
        json::<LiveWindowSnapshot>(
            root,
            &["window", "filter", "--window", &win, "--query", query],
        )
    };
    let snapshot = explorer(&["1", "--expand", "dir/a"]);
    let tree = viewport();
    assert_eq!(tree.layout, ExplorerLayout::Tree);
    assert_eq!(tree.provenance, snapshot.provenance);
    assert_eq!(
        tree.view_revision,
        snapshot.state.review().unwrap().view_revision
    );
    assert_eq!(tree.viewport_status, ViewportStatus::Ready);
    assert_eq!(tree.range_rows, 5);
    let last = &tree.rows[4];
    assert_eq!(last.icon, ExplorerIcon::FolderClosed);
    let paint = last.paint.as_ref().unwrap();
    assert_eq!(paint.display_label, "b/deep");
    assert_eq!(paint.badge.as_deref(), Some("2"));
    let page = read_rows(
        root,
        &win,
        &["--range", "viewport", "--offset", "2", "--limit", "2"],
    );
    assert_eq!(page.rows, tree.rows[2..4]);
    filter("C.java");
    let filtered = viewport();
    assert_eq!(filtered.layout, ExplorerLayout::List);
    assert_eq!(filtered.saved_layout, ExplorerLayout::Tree);
    assert_eq!(filtered.total_rows, 1);
    assert_eq!(filtered.filter.query, "C.java");
    let paint = filtered.rows[0].paint.as_ref().unwrap();
    assert_eq!(paint.display_label, "C.java");
    assert_eq!(paint.parent_label.as_deref(), Some("dir/b/deep"));
    assert_eq!(paint.badge.as_deref(), Some("+1  −0"));
    filter("nothing-here");
    let empty = viewport();
    assert_eq!(empty.viewport_status, ViewportStatus::Empty);
    assert_eq!(empty.rows, []);
    assert_eq!(empty.viewport, None);
    filter("C.java");
    explorer(&["2", "--visibility", "hide"]);
    let hidden = viewport();
    assert_eq!(hidden.viewport_status, ViewportStatus::Hidden);
    assert_eq!(hidden.total_rows, 1);
    assert_eq!(hidden.range_rows, 0);
    assert_eq!(hidden.rows, []);
    assert_eq!(hidden.viewport, None);
    let logical = read_rows(root, &win, &[]);
    assert_eq!(logical.rows.len(), 1);
    assert_eq!(logical.rows[0].paint, None);
    let with_palette: LiveWindowSnapshot = json(
        root,
        &["window", "commands", "--window", &win, "--query", "Ctrl+P"],
    );
    assert!(with_palette.command_palette.is_some());
    assert_eq!(viewport(), hidden);
    let after: LiveWindowSnapshot = json(root, &["window", "show", "--window", &win]);
    assert_eq!(after.command_palette, with_palette.command_palette);
    assert_eq!(after.state, with_palette.state);
    let _: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    await_exit(gui, root, &win);
}

fn long_fixture(root: &Path) {
    fs::create_dir(root.join("new")).unwrap();
    for i in 0..40 {
        fs::write(root.join(format!("new/file{i:02}.md")), format!("line {i}")).unwrap();
    }
    fixture(root);
}

#[test]
fn explorer_clip_matches_the_headless_selection_at_fractional_scale() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    long_fixture(root);
    let gui = Desktop(
        cli(root)
            .args([
                "review",
                "gui",
                "--headless",
                "--session",
                "tree",
                "--scale-percent",
                "125",
            ])
            .spawn()
            .unwrap(),
    );
    let (gui, win) = registered(root, gui);
    check_resize(root, &win, "761", "463", "initial.png");
    let selected: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "select-file",
            "--window",
            &win,
            "--if-revision",
            "1",
            "--path",
            "file20.md",
        ],
    );
    let visible = read_rows(root, &win, &["--range", "viewport"]);
    let view = visible.viewport.as_ref().unwrap();
    assert_eq!(view.pixels_per_point, selected.pixels_per_point);
    assert_eq!(visible.selected_file, selected.selected_file);
    assert_eq!(visible.total_rows, 44);
    assert!(view.first_number > 1);
    assert_eq!(view.first_number, visible.rows[0].number);
    assert_eq!(view.last_number, visible.rows.last().unwrap().number);
    assert_eq!(view.first_path, visible.rows[0].item.path);
    assert!(!view.first_is_folder);
    assert_eq!(visible.range_rows, visible.rows.len());
    let mut clipped = false;
    for row in &visible.rows {
        let paint = row.paint.as_ref().unwrap();
        let b = paint.visible_bounds;
        assert!(b.bottom > b.top && b.right > b.left);
        assert_eq!(b.top, paint.bounds.top.max(view.clip.top));
        assert_eq!(b.bottom, paint.bounds.bottom.min(view.clip.bottom));
        clipped |= b != paint.bounds;
    }
    assert!(clipped, "{visible:?}");
    let expanded = read_rows(root, &win, &[]);
    assert_eq!(expanded.rows.len(), 44);
    assert_eq!(
        expanded.rows.iter().filter(|r| r.paint.is_some()).count(),
        visible.rows.len()
    );
    let row = visible.rows.iter().find(|r| r.selected).unwrap();
    assert_eq!(row.item.path.as_str(), "file20.md");
    assert_eq!(row.paint.as_ref().unwrap().display_label, "file20.md");
    let b = row.paint.as_ref().unwrap().visible_bounds;
    let shot = capture(root, &win, "selection.png");
    let png = image::open(root.join("selection.png")).unwrap().into_rgb8();
    assert_eq!(shot.width_px, png.width());
    let x = u32::try_from(b.left + 5).unwrap();
    let y = u32::try_from(i32::midpoint(b.top, b.bottom)).unwrap();
    assert_eq!(png.get_pixel(x, y).0, [24, 59, 59]);
    assert_ne!(png.get_pixel(x - 8, y).0, [24, 59, 59]);
    assert_ne!(png.get_pixel(x, y + 64).0, [24, 59, 59]);
    let _: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    await_exit(gui, root, &win);
}
