use facet::Facet;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::process::Output;
use std::sync::Barrier;
use std::thread;
use teamy_git::operations::WorkspaceOperation;
use teamy_git::paths::AppHome;
use teamy_git::store::SessionStore;
use teamy_git::store::StoredWorkspace;
use teamy_git_fixtures::commit;
use teamy_git_fixtures::init;
use teamy_git_fixtures::snapshot;
use teamy_git_projects::Catalogue;
use teamy_git_projects::DiscoveredProject;
use tempfile::TempDir;

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_teamy-git"))
        .current_dir(root)
        .env("TEAMY_GIT_HOME", root.join("home"))
        .env("TEAMY_GIT_CACHE", root.join("cache"))
        .env_remove("CLICOLOR_FORCE")
        .args(args)
        .output()
        .unwrap()
}

fn json<T: Facet<'static>>(root: &Path, args: &[&str]) -> T {
    let output = run(root, args);
    assert!(
        output.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    facet_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn scope_is_explicit_atomic_and_source_preserving() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let list = ["workspace", "list"];
    let initial: StoredWorkspace = json(root, &list);
    assert_eq!(initial.roots, Vec::<String>::new());
    assert!(!root.join("home").exists());
    for args in [
        &["locate", "--workspace"][..],
        &["repo", "list", "--workspace"],
        &["workspace", "add"],
    ] {
        assert!(!run(root, args).status.success());
    }
    let projects = root.join("projects");
    let repo = projects.join("sample-project");
    fs::create_dir_all(&repo).unwrap();
    init(&repo);
    fs::write(repo.join("Cargo.toml"), "[package]\nname='other_crate'\n").unwrap();
    let _ = commit(&repo);
    let original = snapshot(&projects);
    let add = ["workspace", "add", "--root", "projects", "--root", "other"];
    assert!(!run(root, &add).status.success());
    assert_eq!(initial, json(root, &list));
    fs::create_dir(root.join("other")).unwrap();
    let workspace: StoredWorkspace = json(root, &add);
    assert_eq!(workspace.roots.len(), 2);
    assert_eq!(workspace, json(root, &add));
    assert_eq!(workspace, json(root, &list));
    let paths: Vec<String> = json(
        root,
        &[
            "repo",
            "list",
            "--workspace",
            "--query",
            "projects SAMPLE_PROJ",
        ],
    );
    assert_eq!(paths.len(), 1);
    assert!(paths[0].ends_with("sample-project"));
    let entries: Vec<DiscoveredProject> =
        json(root, &["locate", "--workspace", "--name", "OTHER-CRATE"]);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path_on_disk, paths[0]);
    assert_eq!(entries[0].is_dirty, None);
    let catalogue: Catalogue = json(root, &["locate", "--workspace", "--catalogue", "--status"]);
    assert_eq!(catalogue.coverage.backend, "explicit_roots");
    assert_eq!(catalogue.projects[0].project.is_dirty, Some(false));
    let text = run(root, &["--output-format", "text", "locate", "--workspace"]);
    assert!(text.status.success());
    assert_eq!(String::from_utf8(text.stdout).unwrap().trim(), paths[0]);
    assert!(
        !run(root, &["locate", "--workspace", "--root", "other"])
            .status
            .success()
    );
    fs::remove_dir(root.join("other")).unwrap();
    let removed: StoredWorkspace = json(root, &["workspace", "remove", "--root", "other"]);
    assert_eq!(removed.roots.len(), 1);
    let empty: StoredWorkspace = json(root, &["workspace", "remove", "--root", "projects"]);
    assert_eq!(empty, initial);
    assert!(
        original == snapshot(&projects),
        "workspace commands changed a source checkout"
    );
}

#[test]
fn simultaneous_edits_merge_and_unknown_versions_stay_untouched() {
    let temp = TempDir::new().unwrap();
    let store = SessionStore::new(AppHome(temp.path().join("home")));
    let barrier = Barrier::new(4);
    thread::scope(|scope| {
        for i in 0..4 {
            let root = temp.path().join(format!("folder {i}"));
            fs::create_dir(&root).unwrap();
            let barrier = &barrier;
            let store = &store;
            scope.spawn(move || {
                barrier.wait();
                WorkspaceOperation::add(store, &[root.display().to_string()]).unwrap();
            });
        }
    });
    assert_eq!(store.workspace().unwrap().roots.len(), 4);
    let path = store.app_home().0.join("workspace.json");
    let future = r#"{"schema_version":99,"roots":[]}"#;
    fs::write(&path, future).unwrap();
    let _ = WorkspaceOperation::add(&store, &[temp.path().display().to_string()]).unwrap_err();
    assert_eq!(fs::read_to_string(&path).unwrap(), future);
}

#[test]
fn recent_folders_and_archive_preserve_review_data() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    for name in ["old", "new", "manual"] {
        fs::create_dir(root.join(name)).unwrap();
    }
    fs::write(root.join("old/file.txt"), "before").unwrap();
    fs::write(root.join("new/file.txt"), "after").unwrap();
    let initial: Vec<String> = json(root, &["recent-folders", "list"]);
    assert_eq!(initial, Vec::<String>::new());
    let opened = run(
        root,
        &[
            "review",
            "folders",
            "--base",
            "old",
            "--head",
            "new",
            "--session",
            "folder-review",
        ],
    );
    assert!(
        opened.status.success(),
        "{}",
        String::from_utf8_lossy(&opened.stderr)
    );
    let recent: Vec<String> = json(root, &["recent-folders", "list"]);
    assert_eq!(recent.len(), 2);
    let added: Vec<String> = json(root, &["recent-folders", "add", "--path", "manual"]);
    assert_eq!(added.len(), 3);
    assert!(added[0].ends_with("manual"));
    let removed: Vec<String> = json(root, &["recent-folders", "remove", "--path", "old"]);
    assert_eq!(removed.len(), 2);
    assert_eq!(
        removed,
        json::<Vec<String>>(root, &["recent-folders", "list"])
    );
    let session_file = root.join("home/sessions/folder-review/session.json");
    let session = fs::read(&session_file).unwrap();
    let archived: StoredWorkspace =
        json(root, &["session", "archive", "--session", "folder-review"]);
    assert_eq!(archived.archived_reviews, ["folder-review"]);
    assert_eq!(session, fs::read(&session_file).unwrap());
    let restored: StoredWorkspace = json(
        root,
        &[
            "session",
            "archive",
            "--session",
            "folder-review",
            "--restore",
        ],
    );
    assert_eq!(restored.archived_reviews, Vec::<String>::new());
    assert_eq!(session, fs::read(&session_file).unwrap());
    let recovered: Vec<String> = json(root, &["recent-folders", "add", "--path", "old"]);
    assert_eq!(recovered.len(), 3);
    assert_eq!(
        fs::read_to_string(root.join("old/file.txt")).unwrap(),
        "before"
    );
    assert_eq!(
        fs::read_to_string(root.join("new/file.txt")).unwrap(),
        "after"
    );
}
