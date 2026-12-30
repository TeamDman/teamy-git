use std::fs;
use std::process::Command;
use std::process::Output;
use teamy_git_review::operations::RepoActivityDiscoverySource;
use teamy_git_review::operations::ReposActivityReport;
use tempfile::TempDir;

fn teamy_git(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_teamy-git"))
        .args(args)
        .output()
        .expect("run teamy-git")
}

fn create_temp_repos_fixture() -> TempDir {
    let temp = TempDir::new().unwrap();

    let synced = temp.path().join("synced-repo");
    fs::create_dir_all(&synced).unwrap();
    teamy_git_fixtures::init(&synced);
    fs::write(synced.join("README.md"), "synced\n").unwrap();
    let synced_head = teamy_git_fixtures::commit(&synced);
    teamy_git_fixtures::reference(&synced, "refs/remotes/origin/main", &synced_head);
    teamy_git_fixtures::append_config(
        &synced,
        "[remote \"origin\"]\n\turl = https://example.invalid/org/synced.git\n[branch \"main\"]\n\tremote = origin\n\tmerge = refs/heads/main",
    );

    let dirty = temp.path().join("dirty-repo");
    fs::create_dir_all(&dirty).unwrap();
    teamy_git_fixtures::init(&dirty);
    fs::write(dirty.join("work.txt"), "initial\n").unwrap();
    let _ = teamy_git_fixtures::commit(&dirty);
    fs::write(dirty.join("work.txt"), "in-progress edit\n").unwrap();
    fs::write(dirty.join("untracked.txt"), "new note\n").unwrap();

    temp
}

#[test]
fn repos_activity_cli_reports_json_text_csv_and_filters_on_temp_repos() {
    let temp = create_temp_repos_fixture();
    let root_str = temp.path().to_str().unwrap();

    let out = teamy_git(&[
        "--output-format",
        "json",
        "repos",
        "activity",
        "--root",
        root_str,
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: ReposActivityReport = facet_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        report.discovery_source,
        RepoActivityDiscoverySource::ExplicitRoots
    );
    assert_eq!(report.since.as_deref(), Some("48h"));
    assert_eq!(report.discovered_count, 2);
    assert_eq!(report.repositories.len(), 1);
    assert_eq!(report.repositories[0].name, "dirty-repo");
    assert!(report.repositories[0].dirty.is_dirty);
    assert_eq!(report.repositories[0].dirty.unstaged_count, 1);
    assert_eq!(report.repositories[0].dirty.untracked_count, 1);
    assert!(!report.repositories[0].sync.has_upstream);

    let text_out = teamy_git(&[
        "--output-format",
        "text",
        "repos",
        "activity",
        "--root",
        root_str,
        "--all",
    ]);
    assert!(text_out.status.success());
    let text = String::from_utf8(text_out.stdout).unwrap();
    assert!(text.contains("dirty-repo"), "{text}");
    assert!(text.contains("synced-repo"), "{text}");
    assert!(text.contains("no remote"), "{text}");
    assert!(text.contains("in sync"), "{text}");

    let csv_out = teamy_git(&[
        "--output-format",
        "csv",
        "repos",
        "activity",
        "--root",
        root_str,
        "--all",
        "--unpushed-only",
    ]);
    assert!(csv_out.status.success());
    let csv = String::from_utf8(csv_out.stdout).unwrap();
    assert!(csv.starts_with("name,path,checkout_kind,branch,"));
    assert!(csv.contains("\"dirty-repo\""), "{csv}");
    assert!(!csv.contains("\"synced-repo\""), "{csv}");

    let limited_out = teamy_git(&[
        "--output-format",
        "json",
        "repos",
        "activity",
        "--root",
        root_str,
        "--all",
        "--limit",
        "1",
    ]);
    assert!(limited_out.status.success());
    let limited: ReposActivityReport = facet_json::from_slice(&limited_out.stdout).unwrap();
    assert_eq!(limited.total_matching, 2);
    assert_eq!(limited.repositories.len(), 1);

    let bad = teamy_git(&["repos", "activity", "--all", "--since", "24h"]);
    assert!(!bad.status.success());
}
