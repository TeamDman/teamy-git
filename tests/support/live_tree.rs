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
