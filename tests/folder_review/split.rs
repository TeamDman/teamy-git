use super::*;
use teamy_git::domain::DiffLayout;
use teamy_git::domain::DiffRow;
use teamy_git::domain::DiffSettings;
use teamy_git::domain::WordWrap;

#[test]
fn unrelated_deletions_and_additions_stay_separate_at_zero_context() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let store = SessionStore::new(AppHome(root.join("home")));
    source(
        root,
        "base",
        &[(
            "demo",
            b"removed\nsame 1\nsame 2\nsame 3\nalpha(old)\nbeta(old)\ntail\n",
        )],
    );
    source(
        root,
        "head",
        &[(
            "demo",
            b"same 1\ninserted\nsame 2\nsame 3\nalpha(new)\ninsert()\nbeta(new)\ntail\n",
        )],
    );
    open_pair(root, &store);
    let split = |context: &str| {
        let output = run(
            root,
            &[
                "files",
                "diff",
                "--session",
                "comparison",
                "--path",
                "demo",
                "--context",
                context,
                "--split",
            ],
        );
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        facet_json::from_slice::<FilesDiffReport>(&output.stdout).unwrap()
    };
    let report = split("0");
    assert_eq!(report.lines.len(), 7);
    let pair = |base_index, head_index| DiffRow {
        base_index,
        head_index,
    };
    assert_eq!(
        report.split_rows.unwrap(),
        [
            pair(Some(0), None),
            pair(None, Some(1)),
            pair(Some(2), Some(4)),
            pair(None, Some(5)),
            pair(Some(3), Some(6)),
        ]
    );
    assert_eq!(report.lines[2].inline.as_ref().unwrap().counterpart_line, 5);
    for radius in ["1", "2", &usize::MAX.to_string()] {
        let all = split(radius);
        let rows = all.split_rows.unwrap();
        for head in [false, true] {
            let expected = all
                .lines
                .iter()
                .enumerate()
                .filter_map(|(i, line)| {
                    (if head { line.head_line } else { line.base_line }).map(|_| i)
                })
                .collect::<Vec<_>>();
            let actual = rows
                .iter()
                .filter_map(|r| if head { r.head_index } else { r.base_index })
                .collect::<Vec<_>>();
            assert_eq!(actual, expected);
        }
        for r in &rows {
            assert!(r.head_index.is_some() || r.base_index.is_some());
            if let (Some(i), Some(j)) = (r.base_index, r.head_index)
                && !all.lines[i].is_change()
            {
                assert_eq!(i, j);
            }
        }
    }
}

#[test]
fn diff_settings_preserve_unspecified_fields_and_require_matching_revision() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let store = SessionStore::new(AppHome(root.join("home")));
    source(root, "base", &[("demo", b"old\n")]);
    source(root, "head", &[("demo", b"new\n")]);
    let opened = open_pair(root, &store);
    let show = || {
        store
            .load_view(&opened.session_id, &opened.view_id)
            .unwrap()
    };
    let initial = show();
    assert_eq!(initial.diff, DiffSettings::default());
    let set = |rev: &str, args: &[&str]| {
        run(
            root,
            &[
                &[
                    "view",
                    "diff",
                    "set",
                    "--session",
                    "comparison",
                    "--if-revision",
                    rev,
                ][..],
                args,
            ]
            .concat(),
        )
    };
    assert!(!set("1", &[]).status.success());
    assert!(!set("1", &["--context", "0", "--full"]).status.success());
    assert_eq!(show(), initial);
    assert!(!set("1", &["--wrap", "sometimes"]).status.success());
    let output = set(
        "1",
        &["--layout", "split", "--context", "0", "--wrap", "on"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result = facet_json::from_slice::<ViewShowReport>(&output.stdout).unwrap();
    assert_eq!(
        result.diff,
        DiffSettings {
            layout: DiffLayout::Split,
            context: Some(0),
            wrap: WordWrap::On,
            ..DiffSettings::default()
        }
    );
    assert_eq!(result.view_revision.value(), 2);
    assert!(!set("1", &["--layout", "unified"]).status.success());
    assert_eq!(show().diff, result.diff);
    assert!(set("2", &["--layout", "unified"]).status.success());
    assert_eq!(show().diff.context, Some(0));
    assert!(set("3", &["--full"]).status.success());
    assert_eq!(show().diff.wrap, WordWrap::On);
    assert!(set("4", &["--wrap", "off"]).status.success());
    assert_eq!(show().diff.wrap, WordWrap::Off);
    assert!(set("5", &["--wrap", "auto"]).status.success());
    let reset = show();
    assert_eq!(reset.diff, DiffSettings::default());
    assert_eq!(reset.selected_file, initial.selected_file);
    assert_eq!(reset.render_mode, initial.render_mode);
    assert_eq!(reset.open_tabs, initial.open_tabs);
}
