use super::*;

fn comparisons(root: &Path) {
    for side in ["base", "v1", "v2", "v3"] {
        let dir = root.join(side);
        fs::create_dir(&dir).unwrap();
        fs::write(
            dir.join("File.java"),
            if side == "v2" { "v1" } else { side },
        )
        .unwrap();
        if side != "base" {
            fs::write(dir.join("Shared.md"), "Added").unwrap();
            let _: ReviewOpenReport = json(
                root,
                &[
                    "review",
                    "folders",
                    "--base",
                    "base",
                    "--head",
                    side,
                    "--session",
                    side,
                ],
            );
        }
    }
}

#[test]
fn compare_versions_in_place_and_resume_the_remaining_work() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (gui, win) = registered(root, empty_window(root));
    let args = ["window", "compare", "--window", &win];
    let compare = |extra: &[&str]| json::<LiveWindowSnapshot>(root, &[&args[..], extra].concat());
    assert_eq!(
        compare(&[]).compare_picker.unwrap().matching_sessions,
        Some(0)
    );
    comparisons(root);
    let choices = compare(&["--choose", "--query", "v1"]);
    assert_eq!(choices.compare_picker.unwrap().matching_sessions, Some(1));
    assert!(choices.state.review().is_none());
    let list = capture(root, &win, "choices.png");
    let result = compare(&[
        "--session",
        "v1",
        "--session",
        "v2",
        "--session",
        "v3",
        "--query",
        "java",
        "--unseen",
        "--overlap",
        "different",
    ]);
    let picker = result.compare_picker.as_ref().unwrap();
    assert_eq!(picker.total_paths, Some(2));
    assert_eq!((picker.distinct_changes, picker.matching_paths), (3, 1));
    assert_eq!(picker.selected.as_ref().unwrap().variants.len(), 2);
    assert_eq!(
        picker.next_unseen.as_ref().unwrap().session_id.as_str(),
        "v1"
    );
    assert_ne!(list.sha256, capture(root, &win, "compared.png").sha256);
    check_differences(root, &win, &compare);
    let visit = ["--open", "v1", "--path", "File.java", "--if-revision", "1"];
    let rejected = |extra: &[&str]| !run(root, &[&args[..], extra].concat()).status.success();
    assert!(rejected(&["--session", "v1", "--session", "v1"]));
    assert!(rejected(&[
        "--open",
        "v1",
        "--path",
        "Shared.md",
        "--if-revision",
        "1"
    ]));
    assert!(rejected(&[
        "--open",
        "v1",
        "--path",
        "File.java",
        "--if-revision",
        "2"
    ]));
    let _: ViewShowReport = json(
        root,
        &[
            "view",
            "select-file",
            "--session",
            "v1",
            "--path",
            "Shared.md",
            "--if-revision",
            "1",
        ],
    );
    assert!(rejected(&visit));
    let unchanged: LiveWindowSnapshot = json(root, &["window", "show", "--window", &win]);
    assert_eq!(result.compare_picker, unchanged.compare_picker);
    let fresh = compare(&[]).compare_picker.unwrap().next_unseen.unwrap();
    assert_eq!(fresh.view_revision.value(), 2);
    let mut visit = visit;
    visit[5] = "2";
    let open = compare(&visit);
    assert_eq!(open.window_id.as_str(), win);
    assert_eq!(open.state.review().unwrap().session_id.as_str(), "v1");
    assert_eq!(open.selected_file.as_ref().unwrap().as_str(), "File.java");
    assert!(open.compare_picker.is_none());
    mark_selected(root, &win);
    let again = compare(&[]);
    let picker = again.compare_picker.unwrap();
    assert_eq!(picker.reviewed_changes, 1);
    assert_eq!(picker.filter.query, "java");
    assert_eq!(picker.selected.unwrap().variants[0].reviewed_in.len(), 1);
    assert_eq!(picker.next_unseen.unwrap().session_id.as_str(), "v3");
    let second = compare(&["--open", "v3", "--path", "File.java", "--if-revision", "1"]);
    assert_eq!(second.state.review().unwrap().session_id.as_str(), "v3");
    assert_eq!(second.window_id, open.window_id);
    mark_selected(root, &win);
    assert_eq!(compare(&[]).compare_picker.unwrap().matching_paths, 0);
    assert!(compare(&["--dismiss"]).compare_picker.is_none());
    let _: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    await_exit(gui, root, &win);
}

fn check_differences(root: &Path, win: &str, compare: &impl Fn(&[&str]) -> LiveWindowSnapshot) {
    use teamy_git::domain::ChangeDifference;
    let fresh = compare(&["--difference", "new"]).compare_picker.unwrap();
    assert_eq!(fresh.matching_paths, 0);
    assert_eq!(fresh.differences.diverged, 1);
    assert_eq!(fresh.differences.new, 0);
    let matching = compare(&["--difference", "diverged"])
        .compare_picker
        .unwrap();
    assert_eq!(matching.matching_paths, 1);
    assert_eq!(matching.filter.difference, Some(ChangeDifference::Diverged));
    assert_eq!(
        matching.selected.unwrap().difference,
        Some(ChangeDifference::Diverged)
    );
    for extra in [
        &["--choose", "--difference", "new"][..],
        &["--dismiss", "--difference", "new"],
        &["--overlap", "common", "--difference", "new"],
    ] {
        assert!(
            !run(
                root,
                &[&["window", "compare", "--window", win][..], extra].concat()
            )
            .status
            .success()
        );
    }
    compare(&["--query", "java", "--unseen", "--overlap", "different"]);
}

fn mark_selected(root: &Path, win: &str) {
    let _: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "mark",
            "--window",
            win,
            "--status",
            "reviewed",
            "--path",
            "File.java",
            "--if-revision",
            "1",
        ],
    );
}

#[test]
fn launcher_compares_only_the_batch_the_user_saw_and_reuses_it_in_place() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let version = |name: &str| {
        for side in ["base", "head"] {
            let folder = root.join(side).join(name);
            fs::create_dir_all(folder.join("src")).unwrap();
            fs::write(folder.join("src/File.java"), side).unwrap();
            fs::write(folder.join("generated.log"), side).unwrap();
        }
    };
    version("a");
    version("b");
    let (gui, win) = registered(root, empty_window(root));
    let call = |cmd: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], cmd, &["--window", &win]].concat())
    };
    let batch = call(&[
        "launcher",
        "--mode",
        "folders",
        "--base",
        "base",
        "--head",
        "head",
        "--all-sources",
    ]);
    assert_eq!(batch.folder_batch, ["a/src", "b/src"]);
    assert!(batch.folder_pair.is_none());
    assert_eq!(batch.launcher_picker, None);
    let selected = capture(root, &win, "batch.png");
    let filtered = call(&["launcher", "--picker", "pairs", "--query", "a/src"]);
    assert_eq!(filtered.matching_folder_pairs, Some(1));
    assert_eq!(filtered.folder_batch, batch.folder_batch);
    assert_ne!(capture(root, &win, "choices.png").sha256, selected.sha256);
    reject_invalid_batch_actions(root, &win);
    call(&["launcher"]);
    version("arrived-later");
    let results = call(&["submit"]);
    assert_eq!(
        results.state,
        WindowState::Launcher {
            saved_session_count: 2
        }
    );
    assert!(results.pending_operation.is_none() && results.batch_progress.is_none());
    let picker = results.compare_picker.unwrap();
    assert_eq!(picker.sessions.len(), 2);
    assert_eq!(picker.total_paths, Some(1));
    let first = picker.next_unseen.unwrap();
    let review = call(&[
        "compare",
        "--open",
        first.session_id.as_str(),
        "--path",
        "File.java",
        "--if-revision",
        "1",
    ]);
    assert_eq!(review.window_id, batch.window_id);
    assert_eq!(review.matching_files, 1);
    mark_selected(root, &win);
    let repeat = call(&["launcher", "--pair", "b/src", "--pair", "a/src"]);
    assert_eq!(repeat.folder_batch, ["b/src", "a/src"]);
    let repeated = call(&["submit"]);
    let second = repeated.compare_picker.unwrap();
    assert_eq!(second.reviewed_changes, 1);
    assert_eq!(
        second.sessions,
        [picker.sessions[1].clone(), picker.sessions[0].clone()]
    );
    assert_eq!(repeated.state, results.state);
    call(&["compare", "--dismiss"]);
    let third = call(&["launcher", "--all-sources"]);
    assert_eq!(third.folder_batch.len(), 3);
    let clear = call(&["launcher", "--clear-pair"]);
    assert_eq!(clear.folder_batch, Vec::<String>::new());
    call(&["close"]);
    await_exit(gui, root, &win);
}

fn reject_invalid_batch_actions(root: &Path, win: &str) {
    for extra in [
        &["launcher", "--session", "explicit"][..],
        &[
            "launcher",
            "--pair",
            "a/src",
            "--pair",
            "b/src",
            "--clear-pair",
        ],
        &["launcher", "--pair", "a/src", "--all-sources"],
        &["launcher", "--pair", "b/src", "--pair", r"b\src"],
        &["submit", "--cancel"],
        &["submit"],
    ] {
        assert!(
            !run(root, &[&["window"][..], extra, &["--window", win]].concat())
                .status
                .success()
        );
    }
}

#[test]
fn version_diff_stays_on_the_selected_path_without_editing_a_review() {
    use teamy_git::domain::DiffLayout;
    use teamy_git::domain::DiffSide;
    use teamy_git::domain::WordWrap;
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (gui, win) = registered(root, empty_window(root));
    comparisons(root);
    let args = ["window", "variants", "--window", &win];
    let rejected = |extra: &[&str]| !run(root, &[&args[..], extra].concat()).status.success();
    assert!(rejected(&[]));
    let results = json::<LiveWindowSnapshot>(
        root,
        &[
            "window",
            "compare",
            "--window",
            &win,
            "--session",
            "v1",
            "--session",
            "v2",
            "--session",
            "v3",
            "--query",
            "java",
            "--overlap",
            "different",
        ],
    );
    let compare = results.compare_picker.unwrap();
    let report = capture(root, &win, "report.png");
    let call = |extra: &[&str]| {
        let state = json::<LiveWindowSnapshot>(root, &[&args[..], extra].concat());
        assert_eq!(state.window_id.as_str(), win);
        assert_eq!(state.state, results.state);
        state.compare_picker.unwrap()
    };
    let diff = |extra: &[&str]| call(extra).variant_diff.unwrap();
    let both = diff(&["--path", "File.java"]);
    assert_eq!(both.summary.left.session_id.as_str(), "v1");
    assert_eq!(both.summary.right.session_id.as_str(), "v3");
    assert_eq!(both.summary.side, DiffSide::Head);
    assert_eq!(both.position.change, Some(1));
    assert_eq!(both.settings.layout, DiffLayout::Split);
    assert!(!both.same_entry);
    assert_ne!(report.sha256, capture(root, &win, "heads.png").sha256);
    for invalid in [
        &["--left", "v2"][..],
        &["--right", "v1"],
        &["--left", "v1", "--right", "v1"],
        &["--left", "v1", "--right", "missing"],
        &["--path", "Shared.md"],
        &["--change", "3"],
        &["--right-line", "1", "--column", "9"],
        &["--swap", "--side", "base"],
        &["--column", "2"],
        &["--left-line", "1", "--right-line", "1"],
        &["--expand", "1"],
    ] {
        assert!(rejected(invalid), "{invalid:?}");
    }
    assert_eq!(diff(&[]), both);
    let jump = diff(&["--right-line", "1", "--column", "2"]);
    assert_eq!(jump.position.column, Some(2));
    assert_eq!(jump.position.side, Some(DiffSide::Head));
    let left = diff(&["--left-line", "1"]);
    assert_eq!(left.position.side, Some(DiffSide::Base));
    assert_eq!(diff(&["--change", "next"]).position.change, Some(1));
    let swaps = diff(&["--swap"]);
    assert_eq!(swaps.summary.left, both.summary.right);
    assert_eq!(swaps.summary.right, both.summary.left);
    let layout = diff(&["--layout", "unified", "--full", "--wrap", "off"]);
    assert_eq!(layout.settings.layout, DiffLayout::Unified);
    assert_eq!(layout.settings.context, None);
    assert_eq!(layout.settings.wrap, WordWrap::Off);
    let bases = diff(&["--side", "base"]);
    assert_eq!(bases.summary.side, DiffSide::Base);
    assert!(bases.same_entry);
    assert_eq!(bases.settings, layout.settings);
    assert_eq!(bases.position.change_count, 0);
    assert!(rejected(&["--change", "next"]));
    let identical = diff(&["--left", "v1", "--right", "v2", "--side", "head"]);
    assert!(identical.same_entry);
    assert_eq!(call(&["--dismiss"]), compare);
    assert!(rejected(&["--dismiss"]));
    assert_eq!(
        json::<LiveWindowSnapshot>(root, &["window", "compare", "--window", &win])
            .compare_picker
            .unwrap(),
        compare
    );
    close_window(gui, root, &win);
}

#[test]
fn match_release_tags_and_preserve_only_the_confirmed_pairs_across_filters() {
    use teamy_git_fixtures::annotated_tag;
    use teamy_git_fixtures::reference;
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    fs::create_dir(repo.join("src")).unwrap();
    fs::write(repo.join("src/A.java"), "old").unwrap();
    let pin = commit(&repo);
    let add = |name: &str| {
        reference(&repo, &format!("refs/tags/v-{name}"), "HEAD");
        let path = root.join(format!("out/mc-{name}/src"));
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("A.java"), name).unwrap();
    };
    add("1");
    add("2");
    annotated_tag(&repo, "v-3");
    let (gui, win) = registered(root, empty_window(root));
    let call = |cmd: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], cmd, &["--window", &win]].concat())
    };
    let args = [
        "launcher",
        "--mode",
        "folders",
        "--base",
        "repo",
        "--head",
        "out",
        "--tag-prefix",
        "v-",
        "--folder-prefix",
        "mc-",
        "--base-prefix",
        "src",
    ];
    let initial = call(&args);
    assert_eq!(initial.folder_tag_prefix.as_deref(), Some("v-"));
    assert_eq!(initial.folder_prefix.as_deref(), Some("mc-"));
    assert_eq!(initial.folder_base_prefix.as_deref(), Some("src"));
    assert!(initial.folder_base_commit.is_none());
    assert_eq!(initial.folder_tag_pins, []);
    assert!(
        !run(root, &["window", "submit", "--window", &win])
            .status
            .success()
    );
    let before = capture(root, &win, "tags.png");
    let picker = call(&["launcher", "--picker", "pairs"]);
    assert_eq!(picker.matching_folder_pairs, Some(2));
    assert_ne!(before.sha256, capture(root, &win, "tag-picker.png").sha256);
    // An extra folder appears after the user has seen the picker.
    add("4");
    let selected = call(&["launcher", "--all-sources"]);
    assert_eq!(selected.folder_batch, ["mc-1/src", "mc-2/src"]);
    assert_eq!(selected.folder_tag_pins.len(), 2);
    assert!(
        selected
            .folder_tag_pins
            .iter()
            .all(|p| p.commit.as_str() == pin)
    );
    let narrow = call(&["launcher", "--picker", "pairs", "--query", "mc-1"]);
    assert_eq!(narrow.matching_folder_pairs, Some(1));
    assert_eq!(narrow.folder_tag_pins, selected.folder_tag_pins);
    call(&["launcher"]);
    let result = call(&["submit"]);
    assert_eq!(result.window_id, initial.window_id);
    let sessions = result.compare_picker.unwrap().sessions;
    assert_eq!(sessions.len(), 2);
    let saved: SessionListReport = json(root, &["session", "list"]);
    for session in &saved.sessions {
        let git = session
            .source
            .folders
            .as_ref()
            .unwrap()
            .base_git
            .as_ref()
            .unwrap();
        assert_eq!(git.commit.as_str(), pin);
        assert_eq!(git.prefix.as_ref().unwrap().as_str(), "src");
        assert!(sessions.contains(&session.session_id));
    }
    call(&["compare", "--dismiss"]);
    let clear = call(&["launcher", "--clear-pair"]);
    assert_eq!(clear.folder_tag_prefix, initial.folder_tag_prefix);
    assert!(clear.folder_tag_pins.is_empty() && clear.folder_batch.is_empty());
    let single = call(&["launcher", "--pair", "mc-4/src"]);
    assert_eq!(single.folder_tag_pins[0].revision, "refs/tags/v-4");
    let review = call(&["submit"]);
    assert_eq!(review.window_id, initial.window_id);
    assert_eq!(review.matching_files, 1);
    assert!(review.folder_tag_prefix.is_none());
    let plain = call(&["launcher", "--clear-base-commit"]);
    assert!(plain.folder_pair.is_none() && plain.folder_tag_pins.is_empty());
    assert!(plain.folder_tag_prefix.is_none() && plain.folder_prefix.is_none());
    assert!(plain.folder_base_prefix.is_none());
    close_window(gui, root, &win);
}

#[test]
fn folder_launcher_can_pin_a_repository_subtree_without_changing_windows() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let repository = root.join("repository");
    fs::create_dir(&repository).unwrap();
    init(&repository);
    for side in ["repository", "projection"] {
        let folder = root.join(side).join("src");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("Changed.java"), side).unwrap();
        fs::write(folder.join("Same.java"), "same").unwrap();
    }
    let pin = commit(&repository);
    let (gui, win) = registered(root, empty_window(root));
    let args = ["window", "launcher", "--window", &win];
    let form = |extra: &[&str]| json::<LiveWindowSnapshot>(root, &[&args[..], extra].concat());
    let rejected = |extra: &[&str]| !run(root, &[&args[..], extra].concat()).status.success();
    assert!(rejected(&["--mode", "commits", "--base-commit", "HEAD"]));
    let pair = form(&[
        "--mode",
        "folders",
        "--base",
        "repository",
        "--head",
        "projection",
        "--pair",
        "src",
    ]);
    assert_eq!(pair.folder_pair.as_deref(), Some("src"));
    assert!(rejected(&["--base-prefix", "src"]));
    let git = form(&[
        "--head",
        "projection/src",
        "--base-commit",
        "HEAD",
        "--base-prefix",
        "src",
    ]);
    assert!(git.folder_pair.is_none());
    assert_eq!(git.folder_base_commit.as_deref(), Some("HEAD"));
    assert_eq!(git.folder_base_prefix.as_deref(), Some("src"));
    let photo = capture(root, &win, "form.png");
    for invalid in [
        &["--all-sources"][..],
        &["--picker", "pairs"],
        &["--base-commit", "HEAD", "--pair", "src"],
        &["--base-commit", "HEAD", "--clear-base-commit"],
    ] {
        assert!(rejected(invalid), "{invalid:?}");
    }
    let picker = form(&["--picker", "base-revision"]);
    assert_eq!(picker.launcher_picker, Some(LauncherPicker::BaseRevision));
    assert_ne!(photo.sha256, capture(root, &win, "revisions.png").sha256);
    let reset = form(&["--clear-base-commit"]);
    assert!(reset.folder_base_commit.is_none() && reset.folder_base_prefix.is_none());
    assert!(rejected(&["--picker", "base-revision"]));
    form(&["--base-commit", &pin, "--base-prefix", "src"]);
    let live: LiveWindowSnapshot = json(root, &["window", "submit", "--window", &win]);
    assert_eq!(live.window_id.as_str(), win);
    assert!(live.folder_base_commit.is_none());
    assert_eq!(live.matching_files, 1);
    assert_eq!(live.selected_file.unwrap().as_str(), "Changed.java");
    let saved: SessionListReport = json(root, &["session", "list"]);
    let pinned = saved.sessions[0]
        .source
        .folders
        .as_ref()
        .unwrap()
        .base_git
        .as_ref()
        .unwrap();
    assert_eq!(pinned.commit.as_str(), pin);
    assert_eq!(pinned.prefix.as_ref().unwrap().as_str(), "src");
    assert_eq!(form(&[]).folder_base_commit.as_deref(), Some(pin.as_str()));
    close_window(gui, root, &win);
}

#[test]
fn shrinking_compare_results_keeps_the_selected_row_in_view() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (gui, win) = registered(root, empty_window(root));
    for id in ["base", "a", "b"] {
        let folder = root.join(id);
        fs::create_dir(&folder).unwrap();
        for n in 1..=6 {
            fs::write(folder.join(format!("file{n}")), id).unwrap();
        }
        if id != "base" {
            let _: ReviewOpenReport = json(
                root,
                &[
                    "review",
                    "folders",
                    "--base",
                    "base",
                    "--head",
                    id,
                    "--session",
                    id,
                ],
            );
        }
    }
    let select = || {
        let result: LiveWindowSnapshot = json(
            root,
            &[
                "window",
                "compare",
                "--window",
                &win,
                "--session",
                "a",
                "--session",
                "b",
                "--difference",
                "diverged",
                "--path",
                "file6",
            ],
        );
        let picker = result.compare_picker.unwrap();
        assert_eq!(picker.matching_paths, 6);
        assert_eq!(picker.selected.unwrap().path.as_str(), "file6");
    };
    select();
    capture(root, &win, "wide.png");
    let small = check_resize(root, &win, "760", "460", "small.png");
    select();
    assert_eq!(
        small.sha256,
        capture(root, &win, "selected-again.png").sha256
    );
    close_window(gui, root, &win);
}
