use super::*;
use teamy_git::domain::DiffLayout;
use teamy_git::domain::DiffSide;

fn sample(root: &Path) {
    for name in ["base", "head"] {
        let source = (1..=120)
            .map(|i| {
                let tag = if matches!(i, 12 | 104) { name } else { "same" };
                format!("value_{i} = {tag};")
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
    assert!(!run(root, &args).status.success());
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
