use super::*;
use teamy_git::domain::RevisionKind;
use teamy_git_fixtures::annotated_tag;
use teamy_git_fixtures::reference;

fn setup(root: &Path, len: usize) -> Vec<String> {
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    let ids: Vec<_> = (0..len)
        .map(|i| {
            fs::write(repo.join("note.md"), format!("version {i}")).unwrap();
            let id = commit(&repo);
            if i == 1 {
                annotated_tag(&repo, "v4.34-1.21.1");
            }
            id
        })
        .collect();
    reference(&repo, "refs/heads/v4.34-1.21.1", &ids[0]);
    reference(&repo, "refs/remotes/origin/main", &ids[1]);
    ids
}

fn navigate(root: &Path, win: &str, args: &[&str]) -> LiveWindowSnapshot {
    json(
        root,
        &[&["window", "revisions", "--window", win][..], args].concat(),
    )
}

#[test]
fn filter_same_named_branch_and_tag_drill_down_then_restore_the_choice() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let ids = setup(root, 3);
    let before = snapshot(&root.join("repo"));
    let (gui, win) = registered(root, empty_window(root));
    let goto = |args: &[&str]| navigate(root, &win, args);
    let show = || json::<LiveWindowSnapshot>(root, &["window", "show", "--window", &win]);
    let reject = |args: &[&str]| {
        let old = show();
        assert!(
            !run(
                root,
                &[&["window", "revisions", "--window", &win][..], args].concat()
            )
            .status
            .success()
        );
        assert_eq!(show(), old);
    };
    reject(&["--action", "next"]);
    let open: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "launcher",
            "--window",
            &win,
            "--repo",
            "repo",
            "--picker",
            "base-revision",
            "--query",
            "4.34 1.21",
        ],
    );
    let start = open.revision_picker.unwrap();
    assert_eq!(start.match_count, 2);
    assert_eq!(start.selected.unwrap().kind, RevisionKind::Branch);
    let second = goto(&["--action", "next"]);
    let tag = second.revision_picker.as_ref().unwrap();
    let expected = "refs/tags/v4.34-1.21.1";
    assert_eq!(tag.selected_number, Some(2));
    assert_eq!(tag.selected.as_ref().unwrap().value, expected);
    reject(&["--kind", "remote", "--query", "origin", "--to", expected]);
    reject(&["--action", "single"]);
    let history = goto(&["--to", expected, "--action", "history"])
        .revision_picker
        .unwrap();
    assert_eq!(history.from, expected);
    assert_eq!(history.kind, RevisionKind::Commit);
    assert_eq!(history.match_count, 2);
    assert_eq!(history.selected.unwrap().value, ids[1]);
    reject(&["--kind", "branch"]);
    reject(&["--action", "history"]);
    goto(&["--action", "last"]);
    reject(&["--action", "single"]);
    assert_eq!(goto(&["--action", "back"]), second);
    let chosen = goto(&["--action", "choose"]);
    assert_eq!(chosen.launcher_picker, None);
    assert_eq!(chosen.revision_picker, None);
    let form = chosen.commit_form.unwrap();
    assert_eq!(form.base, expected);
    assert_eq!(form.head, "HEAD");
    assert_eq!(before, snapshot(&root.join("repo")));
    let _: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    await_exit(gui, root, &win);
}

#[test]
fn single_commit_uses_the_first_parent_across_a_page_break_and_submits_in_place() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let ids = setup(root, 28);
    let before = snapshot(&root.join("repo"));
    let (gui, win) = registered(root, empty_window(root));
    let goto = |args: &[&str]| navigate(root, &win, args);
    let open: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "launcher",
            "--window",
            &win,
            "--repo",
            "repo",
            "--picker",
            "head-revision",
            "--session",
            "one",
        ],
    );
    assert_eq!(open.revision_picker.as_ref().unwrap().loaded_commits, 25);
    let initial = goto(&["--kind", "commit", "--query", &ids[3]]);
    let selection = initial.revision_picker.unwrap();
    assert_eq!(selection.match_count, 1);
    assert_eq!(selection.next.as_ref().unwrap().as_str(), ids[2]);
    assert_eq!(
        selection.selected.unwrap().first_parent.unwrap().as_str(),
        ids[2]
    );
    let staged = goto(&["--action", "single"]);
    let form = staged.commit_form.unwrap();
    assert_eq!(form.base, ids[2]);
    assert_eq!(form.head, ids[3]);
    assert_eq!(form.head_commit.as_ref().unwrap().id.as_str(), ids[3]);
    assert_eq!(staged.state, open.state);
    let opened: LiveWindowSnapshot = json(root, &["window", "submit", "--window", &win]);
    assert_eq!(opened.window_id, open.window_id);
    assert_eq!(opened.commit_form, None);
    let report: SessionShowReport = json(root, &["session", "show", "--session", "one"]);
    assert_eq!(report.comparison.base.as_str(), ids[2]);
    assert_eq!(report.comparison.head.as_str(), ids[3]);
    assert!(
        !run(
            root,
            &[
                "window",
                "revisions",
                "--window",
                &win,
                "--action",
                "choose"
            ]
        )
        .status
        .success()
    );
    let _: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "launcher",
            "--window",
            &win,
            "--picker",
            "head-revision",
        ],
    );
    let empty = goto(&["--kind", "commit", "--query", &ids[1]]);
    assert_eq!(empty.revision_picker.unwrap().match_count, 0);
    let more = goto(&["--action", "older"]).revision_picker.unwrap();
    assert_eq!(more.loaded_commits, 28);
    assert_eq!(more.next, None);
    assert_eq!(more.match_count, 1);
    assert_eq!(more.selected.unwrap().value, ids[1]);
    assert_eq!(goto(&["--action", "back"]).commit_form, Some(form));
    let _: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    await_exit(gui, root, &win);
    assert_eq!(before, snapshot(&root.join("repo")));
}
