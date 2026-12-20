use super::*;
use teamy_git::window_ipc::ChoiceKind;

fn send(root: &Path, command: &str, win: &str, args: &[&str]) -> LiveWindowSnapshot {
    let state: LiveWindowSnapshot = json(
        root,
        &[&["window", command, "--window", win][..], args].concat(),
    );
    assert_eq!(state.window_id.as_str(), win);
    assert_eq!(state.display, WindowDisplay::Headless);
    assert_eq!(
        state.state,
        WindowState::Launcher {
            saved_session_count: 0
        }
    );
    state
}

fn reject(root: &Path, win: &str, args: &[&str]) {
    let old = send(root, "show", win, &[]);
    let output = run(
        root,
        &[&["window", "choices", "--window", win][..], args].concat(),
    );
    assert!(!output.status.success(), "accepted {args:?}");
    assert_eq!(
        send(root, "show", win, &[]),
        old,
        "changed state for {args:?}"
    );
}

#[test]
fn browse_folders_restore_filters_and_fill_only_the_intended_field() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let projects = root.join("projects");
    fs::create_dir_all(projects.join("teamy-docs/notes")).unwrap();
    fs::create_dir(projects.join("teamy-git")).unwrap();
    fs::create_dir(projects.join("other")).unwrap();
    let repo = projects.join("teamy-git");
    init(&repo);
    let before = snapshot(&repo);
    let (gui, win) = registered(root, empty_window(root));
    let launch = |args: &[&str]| send(root, "launcher", &win, args);
    let choose = |args: &[&str]| send(root, "choices", &win, args);
    reject(root, &win, &["--action", "first"]);
    let opened = launch(&[
        "--repo",
        "projects",
        "--picker",
        "repository",
        "--query",
        "TEAMY_",
    ]);
    let choices = opened.choices.unwrap();
    if cfg!(windows) {
        let here = choices.location.as_ref().unwrap();
        assert!(here.drives.iter().any(|drive| projects.starts_with(drive)));
        let pasted = format!("\"{}\"", projects.display());
        let loaded = choose(&["--path", &pasted, "--query", "TEAMY_"]);
        assert_eq!(loaded.choices.as_deref(), Some(&*choices));
    }
    assert_eq!(choices.match_count, 2);
    assert_eq!(choices.selected_number, Some(1));
    assert_eq!(choices.selected.unwrap().key, "teamy-docs");
    for args in [
        &["--to", "other"][..],
        &["--query", "docs", "--to", "teamy-git", "--action", "choose"],
        &["--to", "../projects"],
        &["--action", "up", "--to", "teamy-docs"],
        &["--action", "back"],
        &["--action", "native"],
        &["--action", "use-current", "--to", "teamy-git"],
        &["--path", "does-not-exist"],
    ] {
        reject(root, &win, args);
    }
    let next = choose(&["--action", "next"]).choices.unwrap();
    assert_eq!(next.selected_number, Some(2));
    let selected = next.selected.as_ref().unwrap();
    assert_eq!(selected.kind, ChoiceKind::Repository);
    assert_eq!(selected.value, repo.to_str().unwrap());
    let nested = choose(&["--action", "open"]).choices.unwrap();
    let folder = nested.location.unwrap();
    assert!(folder.can_go_back && folder.git_marker);
    assert_eq!(folder.path, selected.value);
    assert_eq!(nested.match_count, 0);
    assert_eq!(nested.selected_number, None);
    assert_eq!(nested.selected, None);
    reject(root, &win, &["--action", "choose"]);
    assert_eq!(choose(&["--action", "back"]).choices, Some(next));
    let up = choose(&["--path", "teamy-docs", "--action", "open"]);
    assert!(
        up.choices
            .unwrap()
            .location
            .unwrap()
            .path
            .ends_with("notes")
    );
    let parent = choose(&["--action", "up"]).choices.unwrap();
    assert_eq!(parent.selected.unwrap().key, "notes");
    let use_current = choose(&["--action", "use-current"]);
    let form = use_current.commit_form.unwrap();
    assert_eq!(form.repo, projects.join("teamy-docs").to_str().unwrap());
    assert!(use_current.launcher_picker.is_none() && use_current.choices.is_none());
    let other = launch(&["--picker", "repository"]);
    assert_eq!(other.commit_form, Some(form.clone()));
    let dismissed = choose(&["--action", "dismiss"]);
    assert_eq!(dismissed.commit_form, Some(form));
    assert!(dismissed.choices.is_none());
    launch(&["--picker", "workspace-folder"]);
    let saved = choose(&["--path", "..", "--to", "teamy-git", "--action", "choose"]);
    assert_eq!(saved.workspace_root_count, 1);
    assert_eq!(saved.launcher_picker, None);
    let _: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    await_exit(gui, root, &win);
    assert_eq!(snapshot(&repo), before);
}

#[test]
fn jar_navigation_uses_real_entries_and_never_interprets_a_directory_as_a_build() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let builds = root.join("builds");
    fs::create_dir_all(builds.join("build.jar")).unwrap();
    for index in 0..35 {
        fs::write(builds.join(format!("demo-{index:02}.JAR")), b"unparsed").unwrap();
    }
    fs::write(builds.join("build.jar").join("demo-9.jar"), b"unparsed").unwrap();
    let (gui, win) = registered(root, empty_window(root));
    let launch = |args: &[&str]| send(root, "launcher", &win, args);
    let choose = |args: &[&str]| send(root, "choices", &win, args);
    let opened = launch(&[
        "--mode",
        "jars",
        "--base",
        "builds/demo-30.JAR",
        "--picker",
        "base-jar",
    ]);
    assert_eq!(opened.matching_jars, Some(35));
    let choices = opened.choices.unwrap();
    assert_eq!(choices.match_count, 36);
    assert_eq!(choices.selected_number, Some(31));
    assert_eq!(choices.selected.unwrap().kind, ChoiceKind::Jar);
    let first = choose(&["--action", "first"]);
    let first_capture = capture(root, &win, "first-choice.png");
    let page = choose(&["--action", "page-down"]).choices.unwrap();
    assert!(page.selected_number.unwrap() > 1);
    assert_ne!(
        capture(root, &win, "second-choice.png").sha256,
        first_capture.sha256
    );
    assert_eq!(choose(&["--action", "page-up"]).choices, first.choices);
    let last = choose(&["--action", "last"]).choices.unwrap();
    assert_eq!(last.selected.unwrap().kind, ChoiceKind::Folder);
    reject(root, &win, &["--action", "choose"]);
    reject(root, &win, &["--action", "use-current"]);
    reject(root, &win, &["--path", "missing.jar"]);
    reject(root, &win, &["--to", "file:///elsewhere"]);
    let nested = choose(&["--action", "open"]);
    assert_eq!(nested.matching_jars, Some(1));
    let base = choose(&["--action", "open"]).path_form.unwrap();
    assert_eq!(
        base.base,
        builds
            .join("build.jar")
            .join("demo-9.jar")
            .to_str()
            .unwrap()
    );
    assert_eq!(base.head, "");
    launch(&["--picker", "head-jar"]);
    let empty = choose(&["--query", "missing"]);
    assert_eq!(empty.matching_jars, Some(0));
    assert_eq!(empty.choices.unwrap().match_count, 0);
    let picked = choose(&[
        "--path",
        "..",
        "--query",
        "JAR demo_2",
        "--to",
        "demo-23.JAR",
        "--action",
        "choose",
    ]);
    let both = picked.path_form.unwrap();
    assert_eq!(both.base, base.base);
    assert_eq!(both.head, builds.join("demo-23.JAR").to_str().unwrap());
    assert_eq!(picked.launcher_picker, None);
    let _: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    await_exit(gui, root, &win);
}
