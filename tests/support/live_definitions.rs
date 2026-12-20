use super::*;
use teamy_git::domain::DefinitionScope;

fn setup(root: &Path, incomplete: bool) {
    let repo = root.join("code");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    fs::write(repo.join("Stable.java"), "{% project_file_if test %}\r\nclass Stable {\r\n  void resolve() {}\r\n  void run() {}\r\n}").unwrap();
    fs::write(repo.join("Caller.java"), "class Caller {}\n").unwrap();
    if incomplete {
        fs::write(repo.join("Broken.java"), b"\0binary").unwrap();
    }
    let base = commit(&repo);
    fs::write(
        repo.join("Caller.java"),
        "class Caller {\n  void run(){\n    resolve();\n  }\n}\n",
    )
    .unwrap();
    let head = commit(&repo);
    let _: ReviewOpenReport = json(
        root,
        &[
            "review",
            "open",
            "--repo",
            "code",
            "--session",
            "code",
            "--base",
            &base,
            "--head",
            &head,
        ],
    );
    fs::write(repo.join("Stable.java"), "changed on disk").unwrap();
    fs::write(
        repo.join("Untracked.java"),
        "class Local { void resolve() {} }",
    )
    .unwrap();
}

#[test]
fn pinned_definition_opens_at_the_line_and_preserves_the_call_site() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    setup(root, false);
    let before = snapshot(&root.join("code"));
    let (gui, win) = launch(root, "code");
    let call = |args: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], args, &["--window", &win]].concat())
    };
    let reject = |args: &[&str]| {
        assert!(
            !run(
                root,
                &[&["window", "definition", "--window", &win][..], args].concat()
            )
            .status
            .success()
        );
    };
    let initial = call(&["jump", "--line", "3", "--column", "6"]);
    let rev = initial
        .state
        .review()
        .unwrap()
        .view_revision
        .value()
        .to_string();
    let narrow = call(&["definition", "--at-cursor", "--scope", "changed"])
        .definition_picker
        .unwrap();
    assert_eq!(narrow.scope, DefinitionScope::Changed);
    assert_eq!(narrow.symbol.as_deref(), Some("resolve"));
    assert_eq!(narrow.match_count, 0);
    assert!(!narrow.searched_unchanged);
    reject(&["--scope", "head", "--outline"]);
    reject(&["--resume"]);
    reject(&["--at-cursor", "--if-revision", "99"]);
    assert_eq!(call(&["show"]).definition_picker.unwrap(), narrow);

    let single = call(&["definition", "--at-cursor", "--if-revision", &rev]);
    assert_eq!(single.selected_file, initial.selected_file);
    assert_eq!(single.source_position, initial.source_position);
    assert_eq!(single.state, initial.state);
    assert!(single.definition_picker.is_none());
    let file = single.preview.unwrap();
    assert_eq!(file.path.as_str(), "Stable.java");
    assert_eq!(file.focus.unwrap().start_line, 3);
    assert_eq!(file.definition_number, None);
    assert_eq!(call(&["preview", "--dismiss"]), initial);
    let hits = call(&["definition", "--scope", "head", "--symbol", "run"])
        .definition_picker
        .unwrap();
    assert_eq!(hits.match_count, 2);
    assert!(hits.searched_unchanged);
    assert_eq!(hits.files_searched, 2);
    assert!(!hits.selected.as_ref().unwrap().unchanged);
    reject(&["--pick", "2", "--if-revision", "99"]);
    assert_eq!(call(&["show"]).definition_picker.unwrap(), hits);
    let preview = call(&["definition", "--pick", "2", "--if-revision", &rev]);
    assert_eq!(preview.open_tabs, initial.open_tabs);
    assert_eq!(preview.state, initial.state);
    let file = preview.preview.unwrap();
    assert_eq!(file.focus.unwrap().start_line, 4);
    assert_eq!(file.definition_number, Some(2));
    let resumed = call(&["definition", "--resume"]).definition_picker.unwrap();
    assert_eq!(resumed.scope, DefinitionScope::Head);
    assert_eq!(resumed.selected_number, Some(2));
    let hit = resumed.selected.unwrap();
    assert!(hit.unchanged && hit.template);
    assert_eq!(hit.path, file.path);
    assert_eq!(hit.declaration.line, 4);
    assert_eq!(call(&["definition", "--dismiss"]), initial);
    call(&["close"]);
    await_exit(gui, root, &win);
    assert_eq!(before, snapshot(&root.join("code")));
}

#[test]
fn pinned_definition_does_not_auto_follow_a_partial_result() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    setup(root, true);
    let (gui, win) = launch(root, "code");
    let found: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "definition",
            "--window",
            &win,
            "--symbol",
            "resolve",
            "--if-revision",
            "1",
        ],
    );
    let result = found.definition_picker.unwrap();
    assert_eq!(result.match_count, 1);
    assert_eq!(result.skipped_unchanged, 1);
    assert!(found.preview.is_none());
    let _: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    await_exit(gui, root, &win);
}

#[test]
fn pinned_definition_outline_queries_are_reversible_and_picks_use_visible_numbers() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    setup(root, false);
    let (gui, win) = launch(root, "code");
    let call = |args: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], args, &["--window", &win]].concat())
    };
    let initial = call(&["definition", "--outline", "--query", "method RU"]);
    let rev = initial
        .state
        .review()
        .unwrap()
        .view_revision
        .value()
        .to_string();
    let first = initial.definition_picker.unwrap();
    assert_eq!(first.outline_query.as_deref(), Some("method RU"));
    assert_eq!((first.match_count, first.total_count), (1, 2));
    assert_eq!(first.selected.as_ref().unwrap().declaration.line, 2);
    for bad in [
        &["--query", "method"][..],
        &["--pick", "2", "--if-revision", &rev],
        &["--pick", "1", "--if-revision", "99"],
        &["--outline", "--query", &"a".repeat(257)],
    ] {
        assert!(
            !run(
                root,
                &[&["window", "definition", "--window", &win][..], bad].concat()
            )
            .status
            .success()
        );
    }
    assert_eq!(call(&["show"]).definition_picker.unwrap(), first);
    let none = call(&["definition", "--outline", "--query", "nope"])
        .definition_picker
        .unwrap();
    assert_eq!((none.match_count, none.total_count), (0, 2));
    assert_eq!(none.selected_number, None);
    assert!(none.selected.is_none());
    let all = call(&["definition", "--outline"])
        .definition_picker
        .unwrap();
    assert_eq!(all.match_count, 2);
    assert_eq!(all.selected.unwrap().declaration.line, 1);
    assert_eq!(
        call(&["definition", "--outline", "--query", "method RU"])
            .definition_picker
            .unwrap(),
        first
    );
    let jump = call(&["definition", "--pick", "1", "--if-revision", &rev]);
    assert!(jump.definition_picker.is_none());
    assert_eq!(jump.source_position.unwrap().head_line, Some(2));
    call(&["close"]);
    await_exit(gui, root, &win);
}
