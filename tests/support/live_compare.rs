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
    let (gui, win) = registered(root, Desktop(cli(root).arg("gui").spawn().unwrap()));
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
