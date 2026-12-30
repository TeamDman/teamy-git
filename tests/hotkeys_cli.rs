use std::fs;
use std::path::Path;
use std::process::Command;
use std::process::Output;
use teamy_git_review::hotkeys::HotkeyFile;
use teamy_git_review::hotkeys::HotkeyReport;
use tempfile::tempdir;

const ACTION: &str = "review.toggleReviewed";

fn run(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_teamy-git"))
        .current_dir(home)
        .env("TEAMY_GIT_HOME", home)
        .env("TEAMY_GIT_CACHE", home.join("cache"))
        .env_remove("RUST_LOG")
        .args(["--output-format", "json", "hotkeys"])
        .args(args)
        .output()
        .unwrap()
}

fn success(home: &Path, args: &[&str]) -> String {
    let out = run(home, args);
    assert!(out.status.success(), "{args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn report(home: &Path, args: &[&str]) -> HotkeyReport {
    facet_json::from_str(&success(home, args)).unwrap()
}

fn keys(report: &HotkeyReport) -> &[String] {
    &report
        .actions
        .iter()
        .find(|row| row.action == ACTION)
        .unwrap()
        .keys
}

#[test]
fn documented_hotkeys_file_is_accepted_by_the_binary() {
    let temp = tempdir().unwrap();
    let example = include_str!("../docs/hotkeys.md")
        .split_once("```json")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0
        .trim();
    fs::write(temp.path().join("keybindings.json"), example).unwrap();
    let after = report(temp.path(), &["list"]);
    assert_eq!(keys(&after), &["V", "Ctrl+J"]);
    let copy_rel = after
        .actions
        .iter()
        .find(|row| row.action == "review.copyRelativePath")
        .unwrap();
    assert_eq!(copy_rel.keys, vec!["Alt+P", "G G"]);
    let symbol = after
        .actions
        .iter()
        .find(|row| row.action == "review.findSymbol")
        .unwrap();
    assert_eq!(symbol.keys, Vec::<String>::new());
    assert_eq!(symbol.origin, "user");
}

#[test]
fn binary_entry_point_uses_one_guarded_model_without_a_window() {
    let temp = tempdir().unwrap();
    let home = temp.path();
    for command in [
        "actions",
        "list",
        "defaults",
        "overrides",
        "set",
        "add",
        "remove",
        "reset",
    ] {
        assert!(run(home, &[command, "--help"]).status.success());
    }
    assert!(success(home, &["actions"]).contains("review.markReviewedAndAdvance"));
    assert!(success(home, &["actions"]).contains("shell.toggleNavigationBars"));
    assert!(success(home, &["defaults"]).contains("Shift+V"));
    assert!(success(home, &["defaults"]).contains("F10"));
    let before = report(home, &["list"]);
    assert_eq!(keys(&before), &["V"]);
    assert!(!home.join("keybindings.json").exists());
    let assigned = report(
        home,
        &[
            "set",
            "--action",
            ACTION,
            "--key",
            "shift+ctrl+j",
            "--if-revision",
            &before.revision,
        ],
    );
    assert_eq!(keys(&assigned), &["Ctrl+Shift+J"]);
    assert_eq!(keys(&report(home, &["list"])), keys(&assigned));
    assert!(
        !run(
            home,
            &[
                "remove",
                "--action",
                ACTION,
                "--if-revision",
                &before.revision
            ]
        )
        .status
        .success()
    );
    let added = report(home, &["add", "--action", ACTION, "--key", "Q"]);
    assert_eq!(keys(&added), &["Ctrl+Shift+J", "Q"]);
    let changed = report(
        home,
        &["set", "--action", ACTION, "--replace", "Q", "--key", "g g"],
    );
    assert_eq!(keys(&changed), &["Ctrl+Shift+J", "G G"]);
    // Prefix-shadow conflict with review.showLinks (Ctrl+K) in Review scope is rejected.
    assert!(
        !run(home, &["add", "--action", ACTION, "--key", "Ctrl+K Ctrl+S"])
            .status
            .success()
    );
    let single = report(home, &["remove", "--action", ACTION, "--key", "G G"]);
    assert_eq!(keys(&single), &["Ctrl+Shift+J"]);
    let removed = report(home, &["remove", "--action", ACTION]);
    assert_eq!(keys(&removed), Vec::<String>::new());
    let file: HotkeyFile = facet_json::from_str(&success(home, &["overrides"])).unwrap();
    assert_eq!(file.overrides[0].keys, Vec::<String>::new());
    assert_eq!(
        file,
        facet_json::from_str::<HotkeyFile>(
            &fs::read_to_string(home.join("keybindings.json")).unwrap()
        )
        .unwrap()
    );
    assert!(
        !run(home, &["set", "--action", ACTION, "--key", "Ctrl+B"])
            .status
            .success()
    );
    assert!(!run(home, &["reset"]).status.success());
    assert_eq!(keys(&report(home, &["reset", "--action", ACTION])), &["V"]);
    assert_eq!(report(home, &["reset", "--all"]).actions, before.actions);
}
