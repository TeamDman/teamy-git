use super::*;
use teamy_git::domain::DiffSide;
use teamy_git::domain::EolMode;

fn prepare_sources(root: &Path) {
    for (name, text) in [
        ("base", "start\r\nαβ\r\nold\r\nbody\r\nend\r\n"),
        ("head", "start\nαβ\nnew\nbody\nend\n"),
        ("version", "start\r\nαβ\r\nnew\r\nbody\r\nend\r\n"),
    ] {
        fs::create_dir(root.join(name)).unwrap();
        fs::write(root.join(name).join("a.txt"), text).unwrap();
        if name != "base" {
            let _: ReviewOpenReport = json(
                root,
                &[
                    "review",
                    "folders",
                    "--session",
                    name,
                    "--base",
                    "base",
                    "--head",
                    name,
                ],
            );
        }
    }
}

#[test]
fn crlf_alignment_remaps_cursor_and_history_and_persists_in_one_view() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    prepare_sources(root);
    let (gui, win) = launch(root, "head");
    let call = |cmd: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], cmd, &["--window", &win]].concat())
    };
    let initial = call(&["jump", "--base-line", "2", "--column", "2"]);
    let raw = initial.source_position.unwrap();
    assert_eq!((raw.added_line_count, raw.deleted_line_count), (5, 5));
    assert_eq!(raw.head_line, None);
    let before = capture(root, &win, "exact.png");
    call(&["jump", "--line", "4", "--column", "3"]);
    let aligned = call(&[
        "diff",
        "set",
        "--eol",
        "ignore-crlf",
        "--context",
        "0",
        "--layout",
        "split",
        "--if-revision",
        "1",
    ]);
    assert_eq!(aligned.diff.unwrap().eol, EolMode::IgnoreCrlf);
    let cursor = aligned.source_position.unwrap();
    assert_eq!((cursor.head_line, cursor.base_line), (Some(4), Some(4)));
    assert_eq!(
        (cursor.column, cursor.side),
        (Some(3), Some(DiffSide::Head))
    );
    assert_eq!((cursor.added_line_count, cursor.deleted_line_count), (1, 1));
    assert_eq!(cursor.aligned_crlf_lines, 4);
    assert_ne!(capture(root, &win, "aligned.png").sha256, before.sha256);
    let back = call(&["navigate", "--direction", "back", "--if-revision", "2"]);
    let previous = back.source_position.unwrap();
    assert_eq!((previous.head_line, previous.base_line), (Some(2), Some(2)));
    assert_eq!(
        (previous.column, previous.side),
        (Some(2), Some(DiffSide::Base))
    );
    let get_view = || json::<ViewShowReport>(root, &["view", "show", "--session", "head"]);
    let saved = get_view();
    assert_eq!(saved.diff, aligned.diff.unwrap());
    let stale = [
        "window",
        "diff",
        "set",
        "--eol",
        "exact",
        "--if-revision",
        "1",
        "--window",
        &win,
    ];
    assert!(!run(root, &stale).status.success());
    assert_eq!(call(&["show"]).source_position, Some(previous));
    call(&["attach", "--session", "version"]);
    let restored = call(&["attach", "--session", "head"]);
    assert_eq!(restored.source_position.unwrap().aligned_crlf_lines, 4);
    call(&["jump", "--base-line", "2", "--column", "2"]);
    let revision = saved.view_revision.value().to_string();
    let exact = call(&["diff", "set", "--eol", "exact", "--if-revision", &revision]);
    assert_eq!(exact.source_position.unwrap(), raw);
    assert_eq!(get_view().diff.eol, EolMode::Exact);
    close_window(gui, root, &win);
}

#[test]
fn crlf_alignment_in_two_versions_is_local_and_never_claims_byte_equality() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    prepare_sources(root);
    let (gui, win) = launch(root, "head");
    let call = |cmd: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], cmd, &["--window", &win]].concat())
    };
    let review = call(&["show"]);
    call(&[
        "compare",
        "--session",
        "head",
        "--session",
        "version",
        "--path",
        "a.txt",
    ]);
    let diff = |cmd: &[&str]| {
        call(&[&["variants"][..], cmd].concat())
            .compare_picker
            .unwrap()
            .variant_diff
            .unwrap()
    };
    diff(&["--left", "head", "--right", "version"]);
    let raw = diff(&["--left-line", "4", "--column", "2"]);
    assert_eq!(raw.summary.change_count, 1);
    let aligned = diff(&["--eol", "ignore-crlf", "--context", "0"]);
    assert_eq!(aligned.summary.change_count, 0);
    assert_eq!(aligned.position.aligned_crlf_lines, 5);
    assert_eq!(aligned.position.column, Some(2));
    assert_eq!(aligned.position.side, Some(DiffSide::Base));
    assert_eq!(aligned.position.base_line, Some(4));
    assert!(!aligned.same_entry);
    assert_eq!(diff(&["--eol", "exact"]).position, raw.position);
    let done = call(&["variants", "--dismiss"]);
    assert_eq!(done.state, review.state);
    assert_eq!(done.diff, review.diff);
    call(&["compare", "--dismiss"]);
    close_window(gui, root, &win);
}

#[test]
fn crlf_alignment_applies_to_changed_line_search_and_numbered_checks() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let file = "Test.java";
    fs::create_dir(root.join("base")).unwrap();
    fs::create_dir(root.join("head")).unwrap();
    fs::write(
        root.join("base").join(file),
        "start\r\nbefore\r\nstable\r\nold\r\nend\r\n",
    )
    .unwrap();
    fs::write(
        root.join("head").join(file),
        "start\n// TODO\nstable\n// FIXME\nend\n",
    )
    .unwrap();
    let _: ReviewOpenReport = json(
        root,
        &[
            "review",
            "folders",
            "--base",
            "base",
            "--head",
            "head",
            "--session",
            "check",
        ],
    );
    let (gui, win) = launch(root, "check");
    let call = |cmd: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], cmd, &["--window", &win]].concat())
    };
    let search = ["search", "--text", "stable", "--changes-only"];
    let exact = call(&search);
    assert_eq!(exact.search_picker.unwrap().match_count, Some(2));
    call(&["search", "--dismiss"]);
    call(&["diff", "set", "--eol", "ignore-crlf", "--if-revision", "1"]);
    assert_eq!(call(&["search"]).search_picker.unwrap().match_count, None);
    assert_eq!(call(&search).search_picker.unwrap().match_count, Some(0));
    let matched = call(&["search", "--text", "stable", "--side", "base"])
        .search_picker
        .unwrap();
    assert_eq!((matched.base_line, matched.head_line), (Some(3), Some(3)));
    let opened = call(&["search", "--pick", "1", "--if-revision", "2"]);
    assert_eq!(opened.source_position.unwrap().side, Some(DiffSide::Base));
    let options = [
        "--session",
        "check",
        "--eol",
        "ignore-crlf",
        "--content",
        "other",
    ];
    let results: FilesSearchReport = json(
        root,
        &[&["files", "search", "--text", "stable"][..], &options].concat(),
    );
    assert_eq!(results.match_count, 1);
    assert_eq!(results.eol, EolMode::IgnoreCrlf);
    let hit = &results.matches[0];
    assert_eq!(hit.base_bytes.unwrap().start, 15);
    assert_eq!(hit.head_bytes.unwrap().start, 14);
    let checks: FilesChecksReport = json(root, &[&["files", "checks"][..], &options].concat());
    assert_eq!(checks.eol, EolMode::IgnoreCrlf);
    assert_eq!(checks.checks.len(), 2);
    assert_eq!(checks.checks[1].change, 2);
    let list = call(&["checks"]);
    assert_eq!(list.check_picker.unwrap().total_count, 2);
    let revision = opened
        .state
        .review()
        .unwrap()
        .view_revision
        .value()
        .to_string();
    let cursor = call(&["checks", "--pick", "2", "--if-revision", &revision])
        .source_position
        .unwrap();
    assert_eq!((cursor.head_line, cursor.change), (Some(4), Some(2)));
    close_window(gui, root, &win);
}
