use super::*;
use teamy_git::domain::ClassSelection;
use teamy_git::domain::ClassView;
use teamy_git::domain::JarKind;
use teamy_git_jar::fixtures::review_jar;

fn write_jars(root: &Path) {
    for (name, head) in [("base.jar", false), ("head.jar", true)] {
        fs::write(root.join(name), review_jar(head).unwrap()).unwrap();
    }
}

#[test]
fn class_selection_is_live_and_preserves_raw_bytes_and_method_identity() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    write_jars(root);
    let _: ReviewOpenReport = json(
        root,
        &[
            "review",
            "jars",
            "--base",
            "base.jar",
            "--head",
            "head.jar",
            "--session",
            "sample",
        ],
    );
    let (gui, win) = launch(root, "sample");
    let call = |cmd: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], cmd, &["--window", &win]].concat())
    };
    let initial = call(&["show"]);
    assert_eq!(initial.jar.unwrap().kind, JarKind::Bytecode);
    assert_eq!(initial.jar_counts.unwrap().total(), 3);
    let listing = capture(root, &win, "listing.png");
    check_method_selection(root, &win, call);
    let raw = call(&["class", "--class-view", "raw", "--if-revision", "1"]);
    assert_eq!(raw.class_selection.as_ref().unwrap().view, ClassView::Raw);
    assert_ne!(capture(root, &win, "raw.png").sha256, listing.sha256);
    let split = call(&[
        "diff",
        "set",
        "--layout",
        "split",
        "--eol",
        "ignore-crlf",
        "--if-revision",
        "1",
    ]);
    assert_eq!(split.class_selection, raw.class_selection);
    let resource = call(&[
        "select-file",
        "--path",
        "assets/config.json",
        "--if-revision",
        "2",
    ]);
    assert!(resource.class_selection.is_none());
    assert!(
        !run(
            root,
            &["window", "class", "--window", &win, "--if-revision", "3"]
        )
        .status
        .success()
    );
    let back = call(&["navigate", "--direction", "back", "--if-revision", "3"]);
    assert_eq!(back.class_selection, raw.class_selection);
    let reset = call(&["class", "--if-revision", "4"]);
    assert_eq!(reset.class_selection, Some(ClassSelection::default()));
    let lines = call(&[
        "select-file",
        "--path",
        "demo/Shifted.class",
        "--if-revision",
        "4",
    ]);
    assert_eq!(lines.jar.unwrap().kind, JarKind::LineNumbersOnly);
    let changed = call(&[
        "class",
        "--method",
        "convert",
        "--descriptor",
        "(I)I",
        "--if-revision",
        "5",
    ]);
    assert_eq!(
        changed.class_selection.unwrap().method.unwrap().name,
        "convert"
    );
    close_window(gui, root, &win);
}

fn check_method_selection(root: &Path, win: &str, call: impl Fn(&[&str]) -> LiveWindowSnapshot) {
    let method = call(&[
        "class",
        "--method",
        "value",
        "--descriptor",
        "(I)I",
        "--if-revision",
        "1",
    ]);
    let key = method.class_selection.unwrap().method.unwrap();
    assert_eq!(key.name, "value");
    assert_eq!(key.descriptor, "(I)I");
    for args in [
        &[
            "--method",
            "value",
            "--descriptor",
            "()I",
            "--if-revision",
            "1",
        ][..],
        &["--method", "value", "--if-revision", "1"],
        &["--class-view", "raw", "--if-revision", "2"],
    ] {
        let out = run(
            root,
            &[&["window", "class", "--window", win][..], args].concat(),
        );
        assert!(!out.status.success());
        assert_eq!(
            call(&["show"]).class_selection.unwrap().method.as_ref(),
            Some(&key)
        );
    }
}

#[test]
fn jar_picker_and_swap_open_the_same_review_without_an_extra_window() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    write_jars(root);
    let (gui, win) = registered(root, empty_window(root));
    let call = |cmd: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], cmd, &["--window", &win]].concat())
    };
    let initial = call(&["show"]);
    let form = call(&[
        "launcher", "--mode", "jars", "--base", "head.jar", "--picker", "head-jar", "--query",
        "BASE",
    ]);
    assert_eq!(form.launcher_mode, Some(LauncherMode::Jars));
    assert_eq!(form.launcher_picker, Some(LauncherPicker::HeadJar));
    assert_eq!(form.matching_jars, Some(1));
    let picking = capture(root, &win, "picker.png");
    let invalid = run(
        root,
        &[
            "window",
            "launcher",
            "--window",
            &win,
            "--picker",
            "head-folder",
        ],
    );
    assert!(!invalid.status.success());
    let filled = call(&[
        "launcher",
        "--head",
        "base.jar",
        "--swap",
        "--session",
        "sample",
    ]);
    assert!(filled.launcher_picker.is_none());
    assert_ne!(capture(root, &win, "filled.png").sha256, picking.sha256);
    let review = call(&["submit"]);
    assert_eq!(review.window_id, initial.window_id);
    assert_eq!(review.pid, initial.pid);
    assert_eq!(review.matching_files, 3);
    assert_eq!(review.selected_file.unwrap().as_str(), "demo/Counter.class");
    let list: FilesListReport = json(root, &["files", "list", "--session", "sample"]);
    assert_eq!(review.jar, list.files[1].jar);
    assert_eq!(review.jar_counts, list.jar_counts);
    assert_eq!(
        json::<WindowListReport>(root, &["window", "list"])
            .windows
            .len(),
        1
    );
    let diff: FilesDiffReport = json(
        root,
        &[
            "files",
            "diff",
            "--session",
            "sample",
            "--path",
            "demo/Counter.class",
        ],
    );
    assert!(
        diff.lines
            .iter()
            .any(|line| line.head_line.is_some() && line.text.contains("iconst_2"))
    );
    close_window(gui, root, &win);
}
