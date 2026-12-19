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
