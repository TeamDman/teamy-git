use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

fn run_teamy_git(root: &Path, args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_teamy-git"))
        .current_dir(root)
        .env("TEAMY_GIT_HOME", root.join("home"))
        .env("TEAMY_GIT_CACHE", root.join("cache"))
        .env_remove("RUST_LOG")
        .args(["--log-file", "events.ndjson"])
        .args(args)
        .output()
        .expect("failed to execute teamy-git");

    assert!(
        output.status.success(),
        "teamy-git {args:?} failed: status={:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !root.join("events.ndjson").exists(),
        "shape inspection should short-circuit before logging for {args:?}"
    );
    assert!(
        !root.join("home").exists() || fs::read_dir(root.join("home")).unwrap().next().is_none(),
        "shape inspection should not create home state for {args:?}"
    );
    assert!(
        !root.join("cache").exists() || fs::read_dir(root.join("cache")).unwrap().next().is_none(),
        "shape inspection should not create cache state for {args:?}"
    );

    String::from_utf8(output.stdout).expect("shape output should be valid UTF-8")
}

#[test]
fn subcommand_shape_flags_short_circuit_without_required_args() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();

    let run_default = run_teamy_git(root, &["gametest", "run", "--shape"]);
    assert!(
        run_default.contains("TestReceipt (struct)"),
        "{run_default}"
    );
    assert!(run_default.contains("status: TestOutcome"), "{run_default}");
    assert!(run_default.contains("TestOutcome (enum)"), "{run_default}");

    let run_depth_3 = run_teamy_git(root, &["gametest", "run", "--shape=3"]);
    assert!(
        run_depth_3.contains("TestReceipt (struct)"),
        "{run_depth_3}"
    );
    assert!(
        run_depth_3.contains("TestOutputStream (enum)"),
        "{run_depth_3}"
    );

    let activity = run_teamy_git(root, &["repos", "activity", "--shape"]);
    assert!(
        activity.contains("ReposActivityReport (struct)"),
        "{activity}"
    );
    assert!(
        activity.contains("RepoActivityEntry (struct)"),
        "{activity}"
    );

    let group = run_teamy_git(root, &["gametest", "--shape"]);
    assert!(group.contains("is a command group"), "{group}");
    assert!(group.contains("run"), "{group}");
}

#[test]
fn top_level_shape_list_and_show_commands_succeed() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();

    let all = run_teamy_git(root, &["shape", "list"]);
    assert!(all.contains("TestReceipt (struct)"), "{all}");
    assert!(all.contains("ReposActivityReport (struct)"), "{all}");
    assert!(all.contains("RepoActivityEntry (struct)"), "{all}");
    assert!(all.contains("LiveWindowSnapshot (struct)"), "{all}");

    let filtered = run_teamy_git(root, &["shape", "list", "receipt"]);
    assert!(filtered.contains("TestReceipt"), "{filtered}");
    assert!(filtered.contains("DraftExportReceipt"), "{filtered}");
    assert!(filtered.contains("RefreshReceipt"), "{filtered}");

    let receipt = run_teamy_git(root, &["shape", "show", "TestReceipt"]);
    assert!(receipt.contains("TestReceipt (struct)"), "{receipt}");
    assert!(receipt.contains("duration_ms: u64"), "{receipt}");

    let activity_entry = run_teamy_git(root, &["shape", "show", "RepoActivityEntry"]);
    assert!(
        activity_entry.contains("RepoActivityEntry (struct)"),
        "{activity_entry}"
    );
    assert!(
        activity_entry.contains("sync: RepoSyncStatus"),
        "{activity_entry}"
    );
    assert!(
        activity_entry.contains("RepoSyncStatus (struct)"),
        "{activity_entry}"
    );
}
