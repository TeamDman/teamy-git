//! Exercise the installed-style entry point without a network override.
//! The in-process GitHub crate tests own the loopback HTTP adapter.
use facet::Facet;
use std::fs;
use std::fs::OpenOptions;
use std::path::Path;
use std::process::Command;
use std::process::Output;
use tempfile::tempdir;

const DATA: &str = r#"{
    "schema_version":1,"host":"api.github.com","default_user":"test-account",
    "accounts":[{
        "refresh":{"host":"api.github.com","user":"test-account","status":"complete",
          "started_at":"2026-12-04T00:00:00Z","finished_at":"2026-12-04T00:00:05Z",
          "since":null,"pages":1,"requests":1,"rechecked_pages":0,"duplicates":0,
          "observed":2,"stored":2,"removed":0,"newest_starred_at":"2026-12-03T00:00:00Z",
          "last_complete_at":"2026-12-04T00:00:05Z","http_status":200,"rate_remaining":49,
          "rate_reset_unix":null,"retry_after_seconds":null,"error":null},
        "filtered_since":null,
        "records":[
            {"id":101,"full_name":"org/first","url":"https://github.com/org/first",
              "description":"=1, \"quoted\"\nsecond line","language":"Rust","topics":["cli","git"],
              "starred_at":"2026-12-03T00:00:00Z","observed_at":"2026-12-04T00:00:02Z"},
            {"id":100,"full_name":"org/second","url":"https://github.com/org/second",
              "description":null,"language":null,"topics":[],
              "starred_at":"2026-12-01T00:00:00Z","observed_at":"2026-12-04T00:00:02Z"}
        ]
    }]
}"#;

// Decode the public contract independently of the library's stored types.
#[derive(Facet)]
struct Receipt {
    user: String,
    status: String,
    since: Option<String>,
    requests: u32,
    resumed_pages: u32,
    required_requests: Option<u32>,
    error: Option<String>,
    stored: usize,
    last_complete_at: Option<String>,
}

#[derive(Facet)]
struct CatalogOutput {
    refresh: Receipt,
    filtered_since: Option<String>,
    records: Vec<PublicRow>,
}

#[derive(Facet)]
struct PublicRow {
    id: u64,
    full_name: String,
    description: Option<String>,
}

fn invoke(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_teamy-git"))
        .current_dir(home)
        .env("TEAMY_GIT_HOME", home)
        .env("TEAMY_GIT_CACHE", home.join("cache"))
        .env_remove("RUST_LOG")
        .args(["hub", "stars"])
        .args(args)
        .output()
        .unwrap()
}

fn success(home: &Path, args: &[&str]) -> String {
    let result = invoke(home, args);
    assert!(
        result.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap()
}

fn seed(home: &Path) {
    fs::create_dir_all(home.join("hub/stars")).unwrap();
    fs::write(home.join("hub/stars/catalog.json"), DATA).unwrap();
}

#[test]
fn generated_help_and_validation_do_not_require_github_or_configuration() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let group = success(root, &["--help"]);
    assert!(group.contains("list") && group.contains("refresh"));
    for action in ["list", "refresh"] {
        let help = success(root, &[action, "--help"]);
        assert!(help.contains("--user") && help.contains("--since"));
        assert!(help.contains("quota"), "{help}");
        if action == "list" {
            for label in ["Ctrl+R", "Enter", "Esc", "offline"] {
                assert!(help.contains(label), "Missing {label} in {help}");
            }
        }
        assert!(
            !invoke(root, &[action, "--since", "yesterday"])
                .status
                .success()
        );
        assert!(
            !invoke(root, &[action, "--user", "bad/user"])
                .status
                .success()
        );
    }
    assert!(!root.join("hub").exists());
    for command in ["list", "refresh"] {
        let output = invoke(root, &[command]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("--user"));
    }
    assert!(
        !invoke(root, &["refresh", "--user", "alice", "--max-pages", "0"])
            .status
            .success()
    );
    assert!(!root.join("hub").exists());
}

#[test]
fn offline_formats_cutoff_identity_and_saved_user_are_consistent() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    seed(root);
    let auto = success(root, &["list"]);
    let json = success(
        root,
        &["list", "--user", "TEST-ACCOUNT", "--output-format", "json"],
    );
    assert_eq!(json, auto);
    let result: CatalogOutput = facet_json::from_str(&json).unwrap();
    assert_eq!(result.refresh.status, "complete");
    assert_eq!(result.refresh.user, "test-account");
    assert_eq!(result.refresh.stored, 2);
    assert_eq!(
        result.refresh.last_complete_at.as_deref(),
        Some("2026-12-04T00:00:05Z")
    );
    assert_eq!(result.records.len(), 2);
    assert_eq!(result.records[0].full_name, "org/first");
    assert_eq!(result.records[1].full_name, "org/second");
    assert_eq!(
        result.records[0].description.as_deref(),
        Some("=1, \"quoted\"\nsecond line")
    );
    assert_eq!(result.filtered_since, None);
    let filtered = success(
        root,
        &[
            "list",
            "--since",
            "2026-12-02T19:00:00-05:00",
            "--output-format",
            "json",
        ],
    );
    let filtered: CatalogOutput = facet_json::from_str(&filtered).unwrap();
    assert_eq!(
        filtered.filtered_since.as_deref(),
        Some("2026-12-03T00:00:00Z")
    );
    assert_eq!(filtered.records.len(), 1);
    assert_eq!(filtered.records[0].id, 101);
    assert_eq!(filtered.refresh.stored, 2);
    let empty = success(root, &["list", "--since", "0s", "--output-format", "csv"]);
    assert_eq!(empty.lines().count(), 1);
    let csv = success(root, &["list", "--output-format", "csv"]);
    assert!(csv.starts_with("user,id,full_name,url,starred_at,observed_at,"));
    assert!(csv.contains("\"'=1"));
    assert!(csv.contains("\"\"quoted\"\"\nsecond line"));
    let text = success(root, &["list", "--output-format", "text"]);
    assert!(
        text.contains("test-account") && text.contains("complete") && text.contains("org/first")
    );
    assert!(
        !invoke(root, &["list", "--user", "unknown"])
            .status
            .success()
    );
    assert_eq!(
        fs::read_to_string(root.join("hub/stars/catalog.json")).unwrap(),
        DATA
    );
    assert!(!root.join("hub/stars/refresh.lock").exists());
}

#[test]
fn busy_writer_exits_nonzero_after_delivering_the_refresh_receipt() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    seed(root);
    let lease = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(root.join("hub/stars/refresh.lock"))
        .unwrap();
    lease.try_lock().unwrap();
    for format in ["json", "csv", "text"] {
        let out = invoke(
            root,
            &["refresh", "--since", "24h", "--output-format", format],
        );
        assert!(!out.status.success());
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert!(
            stdout.contains("busy") && stdout.contains("test-account"),
            "stderr {}",
            String::from_utf8_lossy(&out.stderr)
        );
        if format == "json" {
            let receipt: Receipt = facet_json::from_str(&stdout).unwrap();
            assert_eq!(receipt.status, "busy");
            assert_eq!(receipt.requests, 0);
            assert_eq!(receipt.stored, 2);
            assert!(receipt.since.as_deref().unwrap().ends_with('Z'));
        }
    }
    assert_eq!(
        fs::read_to_string(root.join("hub/stars/catalog.json")).unwrap(),
        DATA
    );
}

#[test]
fn resume_reports_invalid_or_missing_checkpoints_without_touching_an_old_catalog() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    seed(root);
    let help = success(root, &["refresh", "--help"]);
    assert!(help.contains("--resume"));
    let invalid = invoke(root, &["refresh", "--resume", "--since", "1d"]);
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("--resume cannot be combined"));
    let folder = root.join("hub/stars");
    let checkpoint = folder.join("pending-test-account.json");
    for (data, reason) in [
        (None, "No readable checkpoint"),
        (Some("{"), "Invalid stars checkpoint"),
    ] {
        if let Some(raw) = data {
            fs::write(&checkpoint, raw).unwrap();
        }
        let out = invoke(root, &["refresh", "--resume", "--output-format", "json"]);
        assert!(!out.status.success());
        let receipt: Receipt = facet_json::from_slice(&out.stdout).unwrap();
        assert_eq!(receipt.user, "test-account");
        assert_eq!(receipt.status, "failed");
        assert_eq!(receipt.requests, 0);
        assert_eq!(receipt.stored, 2);
        assert!(receipt.error.as_deref().unwrap().contains(reason));
        assert_eq!(
            fs::read_to_string(folder.join("catalog.json")).unwrap(),
            DATA
        );
    }
    for format in ["text", "csv"] {
        let out = invoke(root, &["refresh", "--resume", "--output-format", format]);
        assert!(!out.status.success());
        let report = String::from_utf8(out.stdout).unwrap();
        assert!(report.contains("Invalid stars checkpoint"));
        if format == "csv" {
            assert!(report.contains("rate_limit,required_requests,resumed_pages,resume_until"));
        }
    }
    assert_eq!(
        fs::read_to_string(folder.join("catalog.json")).unwrap(),
        DATA
    );
}

#[test]
fn offline_cli_reads_a_resumed_4747_star_snapshot_and_preserves_its_receipt() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root);
    let path = root.join("hub/stars/catalog.json");
    let rows = (1..=4_747)
        .map(|id| format!(
            r#"{{"id":{id},"full_name":"org/r{id}","url":"https://github.com/org/r{id}","description":null,"language":null,"topics":[],"starred_at":"2026-12-03T00:00:00Z","observed_at":"2026-12-04T00:00:01Z"}}"#
        ))
        .collect::<Vec<_>>().join(",");
    let (header, _) = DATA.split_once(r#""records":["#).unwrap();
    let catalog = header.replace(r#""schema_version":1"#, r#""schema_version":2"#)
        .replace(r#""pages":1,"requests":1,"rechecked_pages":0"#,
                 r#""pages":48,"requests":48,"rechecked_pages":48,"required_requests":48,"resumed_pages":48,"rate_limit":60,"resume_until":null"#)
        .replace(r#""observed":2,"stored":2,"removed":0"#,
                 r#""observed":4747,"stored":4747,"removed":1"#)
        .replace(r#""rate_remaining":49"#, r#""rate_remaining":12"#)
        + r#""records":["# + &rows + "]}]}";
    fs::write(&path, &catalog).unwrap();
    let json = success(
        root,
        &[
            "list",
            "--since",
            "2026-12-03T00:00:00Z",
            "--output-format",
            "json",
        ],
    );
    let list: CatalogOutput = facet_json::from_str(&json).unwrap();
    assert_eq!(list.records.len(), 4_747);
    assert!(list.records.iter().map(|r| r.id).eq(1..=4_747));
    assert_eq!(list.refresh.status, "complete");
    assert_eq!(list.refresh.requests, 48);
    assert_eq!(list.refresh.resumed_pages, 48);
    assert_eq!(list.refresh.required_requests, Some(48));
    let csv = success(root, &["list", "--output-format", "csv"]);
    assert_eq!(csv.lines().count(), 4_748);
    let text = success(root, &["list", "--output-format", "text"]);
    assert!(text.contains("4747 stars") && text.contains("complete"));
    assert_eq!(fs::read_to_string(path).unwrap(), catalog);
}
