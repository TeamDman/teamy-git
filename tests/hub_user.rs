//! Account preference and scripted output exercise the executable with
//! synthetic storage and never contact a public endpoint.
use facet::Facet;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::process::Output;
use tempfile::tempdir;

#[derive(Facet, Debug, PartialEq, Eq)]
struct Account {
    user: Option<String>,
    source: String,
}

fn hub(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_teamy-git"))
        .current_dir(root)
        .env("TEAMY_GIT_HOME", root)
        .env("TEAMY_GIT_CACHE", root.join("cache"))
        .env_remove("RUST_LOG")
        .arg("hub")
        .args(args)
        .output()
        .unwrap()
}

fn success(root: &Path, args: &[&str]) -> String {
    let result = hub(root, args);
    assert!(
        result.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap()
}

#[test]
fn user_set_and_show_work_across_processes_before_any_scan() {
    let home = tempdir().unwrap();
    let root = home.path();
    let unset: Account = facet_json::from_str(&success(root, &["user", "show"])).unwrap();
    assert_eq!(
        unset,
        Account {
            user: None,
            source: "unset".to_owned()
        }
    );
    assert!(!root.join("hub").exists());
    let help = success(root, &["user", "set", "--help"]);
    assert!(
        help.contains("username") || help.contains("USERNAME"),
        "{help}"
    );
    for action in ["show", "set"] {
        let shape = success(root, &["user", action, "--shape"]);
        assert!(shape.contains("HubUser (struct)"), "{shape}");
    }
    let set = success(root, &["user", "set", "TeamDman"]);
    let model: Account = facet_json::from_str(&set).unwrap();
    assert_eq!(
        model,
        Account {
            user: Some("teamdman".to_owned()),
            source: "configured".to_owned()
        }
    );
    assert_eq!(
        set,
        success(root, &["user", "show", "--output-format", "json"])
    );
    assert_eq!(
        success(root, &["user", "show", "--output-format", "text"]).trim(),
        "teamdman (configured)"
    );
    let csv = success(root, &["user", "show", "--output-format", "csv"]);
    assert_eq!(
        csv.lines().collect::<Vec<_>>(),
        ["user,source", r#""teamdman","configured""#]
    );
    assert!(!root.join("hub/stars").exists());
    for args in [
        &["stars", "list"][..],
        &["stars", "list", "--offline"],
        &["stars", "list", "--output-format", "text"],
    ] {
        let output = hub(root, args);
        assert!(!output.status.success());
        assert_eq!(output.stdout, Vec::<u8>::new());
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains("No local catalog for teamdman"), "{error}");
        assert!(
            !error.contains("Backtrace")
                && !error.contains("SpanTrace")
                && !error.contains("Location:")
        );
    }
    assert!(!root.join("hub/stars").exists());
    let other = hub(root, &["stars", "list", "--user", "octocat"]);
    assert!(String::from_utf8_lossy(&other.stderr).contains("No local catalog for octocat"));
    assert_eq!(set, success(root, &["user", "show"]));
}

#[test]
fn bad_user_does_not_replace_the_preference_and_resume_pins_the_login() {
    let home = tempdir().unwrap();
    let root = home.path();
    success(root, &["user", "set", "First"]);
    let path = root.join("hub/user.json");
    let original = fs::read(&path).unwrap();
    for name in ["bad/name", "  ", "https://github.com/other", ".."] {
        assert!(!hub(root, &["user", "set", name]).status.success());
        assert_eq!(fs::read(&path).unwrap(), original);
    }
    let receipt = hub(root, &["stars", "refresh", "--resume"]);
    assert!(!receipt.status.success());
    let json = String::from_utf8(receipt.stdout).unwrap();
    assert!(
        json.contains(r#""user": "first""#) && json.contains(r#""requests": 0"#),
        "{json}"
    );
    let diagnostic = String::from_utf8(receipt.stderr).unwrap();
    assert!(
        !diagnostic.contains("SpanTrace") && !diagnostic.contains("Backtrace"),
        "{diagnostic}"
    );
    assert!(
        !diagnostic.contains("No readable checkpoint"),
        "failure detail already appears in stdout"
    );
    assert!(root.join("hub/stars/last-failure-first.json").exists());
    assert!(!root.join("hub/stars/catalog.json").exists());
    success(root, &["user", "set", "second"]);
    assert_ne!(fs::read(&path).unwrap(), original);
    assert_eq!(
        success(root, &["user", "show", "--output-format", "text"]).trim(),
        "second (configured)"
    );
}
