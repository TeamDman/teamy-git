use super::*;
use teamy_git::domain::DiffLayout;
use teamy_git::domain::DiffSide;
use teamy_git::domain::WordWrap;

fn sample(root: &Path) {
    for name in ["base", "head"] {
        let source = (1..=120)
            .map(|i| {
                let tag = if matches!(i, 12 | 104) { name } else { "same" };
                if i == 104 {
                    let repeated = "ε word  ".repeat(70);
                    format!("{repeated}value_{i} = {tag};{repeated}")
                } else {
                    format!("value_{i} = {tag};")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        fs::create_dir(root.join(name)).unwrap();
        fs::write(root.join(name).join("sample.txt"), source).unwrap();
    }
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
            "split",
        ],
    );
}

#[test]
fn split_keeps_line_targets_through_hidden_context_and_history() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    sample(root);
    let (gui, win) = launch(root, "split");
    let call = |command: &[&str]| {
        json::<LiveWindowSnapshot>(
            root,
            &[&["window"][..], command, &["--window", &win]].concat(),
        )
    };
    let initial = call(&["show"]);
    assert_eq!(initial.displayed_source_rows, Some(122));
    let full = call(&["diff", "set", "--layout", "split", "--if-revision", "1"]);
    assert_eq!(full.diff.unwrap().layout, DiffLayout::Split);
    assert_eq!(full.displayed_source_rows, Some(120));
    let split = capture(root, &win, "both.png");
    let args = [
        "window",
        "diff",
        "set",
        "--layout",
        "unified",
        "--if-revision",
        "1",
        "--window",
        &win,
    ];
    let rejected = run(root, &args);
    assert!(!rejected.status.success());
    let message = String::from_utf8_lossy(&rejected.stderr);
    assert!(
        message.contains("view_revision") && message.contains("window show"),
        "{message}"
    );
    let changed = call(&["diff", "set", "--context", "0", "--if-revision", "2"]);
    assert_eq!(changed.displayed_source_rows, Some(5));
    assert_eq!(changed.hidden_context_lines, Some(118));
    assert_ne!(capture(root, &win, "changes.png").sha256, split.sha256);
    let base = call(&["jump", "--base-line", "60", "--column", "6"]);
    assert_eq!(base.source_position.unwrap().side, Some(DiffSide::Base));
    assert_eq!(base.hidden_context_lines, Some(117));
    assert_eq!(base.displayed_source_rows, Some(7));
    let left = capture(root, &win, "left.png");
    let head = call(&["jump", "--line", "60", "--column", "6"]);
    assert_eq!(head.source_position.unwrap().side, Some(DiffSide::Head));
    assert_ne!(left.sha256, capture(root, &win, "right.png").sha256);
    let back = call(&["navigate", "--direction", "back", "--if-revision", "3"]);
    assert_eq!(back.source_position, base.source_position);
    let found = call(&["find", "--text", "value_88"]);
    assert_eq!(found.source_position.unwrap().head_line, Some(88));
    assert_eq!(found.hidden_context_lines, Some(116));
    let expanded = call(&["diff", "expand", "--line", "1"]);
    assert_eq!(expanded.hidden_context_lines, Some(105));
    assert_eq!(
        expanded.state.review().unwrap().view_revision,
        back.state.review().unwrap().view_revision
    );
    assert!(
        !run(
            root,
            &["window", "diff", "expand", "--window", &win, "--line", "1"]
        )
        .status
        .success()
    );
    let reset = call(&[
        "diff",
        "set",
        "--layout",
        "unified",
        "--full",
        "--if-revision",
        "4",
    ]);
    assert_eq!(reset.displayed_source_rows, initial.displayed_source_rows);
    assert_eq!(reset.source_position, found.source_position);
    assert_eq!(reset.hidden_context_lines, Some(0));
    call(&["close"]);
    await_exit(gui, root, &win);
}

#[test]
fn pane_sizes_follow_the_view_and_a_pinned_reference_has_its_own_divider() {
    use teamy_git::store::ViewSplitRatios;

    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (opened, _) = live_editor::fixture(root);
    let id = opened.session_id.as_str();
    let (gui, win) = launch(root, id);
    let call = |command: &[&str]| {
        json::<LiveWindowSnapshot>(
            root,
            &[&["window"][..], command, &["--window", &win]].concat(),
        )
    };
    let both = call(&[
        "render-mode",
        "set",
        "--mode",
        "split-markdown",
        "--if-revision",
        "1",
    ]);
    assert_eq!(both.split_ratios, Some(ViewSplitRatios::default()));
    let equal = capture(root, &win, "initial.png");
    let resized = call(&[
        "layout",
        "set",
        "--source-percent",
        "36",
        "--if-revision",
        "2",
    ]);
    assert_eq!(resized.state.review().unwrap().view_revision.value(), 3);
    let ratios = ViewSplitRatios {
        source_ratio: 0.36,
        ..ViewSplitRatios::default()
    };
    assert_eq!(resized.split_ratios, Some(ratios));
    assert_ne!(capture(root, &win, "changed.png").sha256, equal.sha256);
    let args = [
        "window",
        "layout",
        "set",
        "--window",
        &win,
        "--if-revision",
        "2",
        "--reset",
    ];
    assert!(!run(root, &args).status.success());
    let saved: ViewShowReport = json(root, &["view", "show", "--session", id]);
    assert_eq!(saved.split_ratios, ratios);
    check_preview_layout(root, &win, &saved, call);

    let updated: ViewShowReport = json(
        root,
        &[
            "view",
            "layout",
            "set",
            "--session",
            id,
            "--if-revision",
            "3",
            "--explorer-percent",
            "25",
            "--drafts-percent",
            "20",
        ],
    );
    let refreshed = call(&["reload"]);
    assert_eq!(refreshed.split_ratios, Some(updated.split_ratios));
    assert_eq!(refreshed.state.review().unwrap().view_revision.value(), 4);
    call(&["close"]);
    await_exit(gui, root, &win);
    let (gui, win) = launch(root, id);
    let reopened: LiveWindowSnapshot = json(root, &["window", "show", "--window", &win]);
    assert_eq!(reopened.split_ratios, refreshed.split_ratios);
    let restored: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "layout",
            "set",
            "--window",
            &win,
            "--reset",
            "--if-revision",
            "4",
        ],
    );
    assert_eq!(restored.split_ratios, both.split_ratios);
    let _: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    await_exit(gui, root, &win);
}

fn check_preview_layout(
    root: &Path,
    win: &str,
    saved: &ViewShowReport,
    call: impl Fn(&[&str]) -> LiveWindowSnapshot,
) {
    use teamy_git::domain::RenderMode;
    let first = call(&["preview", "--path", "b.md", "--if-revision", "3"]);
    assert_eq!(first.preview.unwrap().source_percent, 50);
    let narrow = call(&["preview", "--source-percent", "40"]);
    let preview = narrow.preview.unwrap();
    assert_eq!(preview.mode, RenderMode::SplitMarkdown);
    assert_eq!(preview.source_percent, 40);
    let _ = capture(root, win, "preview.png");
    assert!(
        !run(
            root,
            &[
                "window",
                "preview",
                "--window",
                win,
                "--source-percent",
                "1"
            ]
        )
        .status
        .success()
    );
    assert_eq!(call(&["show"]).preview.unwrap(), preview);
    let dismissed = call(&["preview", "--dismiss"]);
    assert_eq!(dismissed.split_ratios, Some(saved.split_ratios));
    assert_eq!(
        dismissed.state.review().unwrap().view_revision,
        saved.view_revision
    );
}

#[test]
fn wrapping_changes_presentation_but_preserves_original_lines_and_columns() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    sample(root);
    let (gui, win) = launch(root, "split");
    let call = |command: &[&str]| {
        json::<LiveWindowSnapshot>(
            root,
            &[&["window"][..], command, &["--window", &win]].concat(),
        )
    };
    call(&["resize", "--width", "760", "--height", "460"]);
    let unwrapped = call(&["find", "--text", "value_104 = head"]);
    assert_eq!(unwrapped.diff.unwrap().wrap, WordWrap::Auto);
    assert_eq!(unwrapped.source_position.unwrap().column, Some(561));
    let original = capture(root, &win, "long.png");
    let wrapped = call(&["diff", "set", "--wrap", "on", "--if-revision", "1"]);
    assert_eq!(wrapped.diff.unwrap().wrap, WordWrap::On);
    assert_eq!(wrapped.source_position, unwrapped.source_position);
    assert_eq!(wrapped.find, unwrapped.find);
    assert_eq!(
        wrapped.displayed_source_rows,
        unwrapped.displayed_source_rows
    );
    assert_ne!(capture(root, &win, "wrapped.png").sha256, original.sha256);
    let paired = call(&[
        "diff",
        "set",
        "--layout",
        "split",
        "--context",
        "1",
        "--if-revision",
        "2",
    ]);
    assert_eq!(paired.diff.unwrap().wrap, WordWrap::On);
    let old = call(&["jump", "--base-line", "104", "--column", "567"]);
    let _ = capture(root, &win, "old.png");
    assert_eq!(old.source_position.unwrap().side, Some(DiffSide::Base));
    let horizontal = call(&["diff", "set", "--wrap", "off", "--if-revision", "3"]);
    assert_eq!(horizontal.diff.unwrap().context, Some(1));
    assert_eq!(horizontal.diff.unwrap().layout, DiffLayout::Split);
    assert_eq!(horizontal.source_position, old.source_position);
    call(&["close"]);
    await_exit(gui, root, &win);
}
