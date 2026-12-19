use std::fs;
use std::path::Path;
use std::process::Command;
use teamy_cancellation::CancellationToken;
use teamy_git_projects::CargoCacheKind;
use teamy_git_projects::CatalogueEntry;
use teamy_git_projects::MarkerKind;
use teamy_git_projects::ProjectQuery;
use teamy_git_projects::SourceSelection;
use tempfile::TempDir;

// Use Git as an independent oracle and fixture producer only.
fn git(root: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(root)
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args([
            "-c",
            "core.autocrlf=false",
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn fixture() -> (TempDir, ProjectQuery) {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let repo = root.join("project-a");
    fs::create_dir(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    fs::write(repo.join(".gitignore"), "ignored\n").unwrap();
    fs::write(repo.join("Cargo.toml"),"[package]\nname='crate-one'\nrepository='https://example.org/org/repo'\nhomepage='https://example.org/home'\nauthors=['One','One']\n").unwrap();
    fs::write(repo.join("file"), "v1\n").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "first"]);
    git(
        &repo,
        &[
            "remote",
            "add",
            "origin",
            "https://example.org/org/repo.git",
        ],
    );
    let mut query =
        ProjectQuery::new(SourceSelection::resolve(Some(&root.join("cargo_home")), false).unwrap());
    query.roots = vec![root.into(), repo];
    (temp, query)
}
fn discover(query: &ProjectQuery) -> Vec<CatalogueEntry> {
    CancellationToken::new()
        .with_scope(|cancel| query.discover(&cancel))
        .unwrap()
}

#[test]
fn filters_track_git_state_without_writing_the_index_or_running_drivers() {
    let (temp, mut query) = fixture();
    let repo = temp.path().join("project-a");
    git(
        &repo,
        &[
            "config",
            "filter.probe.clean",
            "echo ran > filter-triggered",
        ],
    );
    fs::write(repo.join(".git/info/attributes"), "file filter=probe\n").unwrap();
    fs::write(repo.join("ignored"), "ignored").unwrap();
    let before = fs::read(repo.join(".git/index")).unwrap();
    let basic = discover(&query);
    assert_eq!(basic[0].project.is_dirty, None);
    assert_eq!(basic[0].project.is_ahead, None);
    query.inspect_status = true;
    query.no_upstream = true;
    query.ahead = true;
    let projects = discover(&query);
    assert_eq!(projects.len(), 1);
    let entry = &projects[0];
    assert_eq!(entry.project.names, ["crate-one", "project-a"]);
    assert_eq!(
        entry.project.authors,
        ["One", "Tester <test@example.invalid>"]
    );
    assert_eq!(
        entry.repository_url_hints,
        [
            "https://example.org/org/repo",
            "https://example.org/org/repo.git"
        ]
    );
    assert!(entry.project.last_activity_on.is_some());
    assert_eq!(entry.markers.len(), 2);
    assert_eq!(entry.project.is_dirty, Some(false));
    assert_eq!(entry.project.is_ahead, Some(true));
    query.dirty = true;
    assert_eq!(discover(&query), []);
    fs::write(repo.join("new"), "new").unwrap();
    let entries = discover(&query);
    assert!(
        entries[0]
            .project
            .dirty_reason
            .as_ref()
            .unwrap()
            .contains("new")
    );
    fs::remove_file(repo.join("new")).unwrap();
    fs::write(repo.join("file"), "v2\n").unwrap();
    assert_eq!(discover(&query).len(), 1);
    assert!(!repo.join("filter-triggered").exists());
    assert_eq!(before, fs::read(repo.join(".git/index")).unwrap());

    fs::remove_file(repo.join(".git/info/attributes")).unwrap();
    git(&repo, &["add", "file"]);
    assert!(
        discover(&query)[0]
            .project
            .dirty_reason
            .as_ref()
            .unwrap()
            .contains("staged")
    );
    git(&repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    assert_eq!(discover(&query), []);
    query.ahead = false;
    assert_eq!(discover(&query)[0].project.is_ahead, Some(false));
    git(&repo, &["branch", "-u", "origin/main"]);
    assert_eq!(discover(&query), []);
    query.no_upstream = false;
    query.dirty = false;
    query.ahead_or_dirty = true;
    assert_eq!(discover(&query).len(), 1);
}

#[test]
fn mixed_metadata_filters_cache_selection_nested_packages_and_git_files() {
    let (temp, mut query) = fixture();
    let root = temp.path();
    let repo = root.join("project-a");
    git(&repo, &["worktree", "add", "--detach", "../linked", "HEAD"]);
    let nested = repo.join("nested");
    let cached = root.join("cargo_home/registry/src/test-index/project-1.0");
    for dir in [&nested, &cached] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("Cargo.toml"), "[package]\nname='nested-package'\n").unwrap();
    }
    let all = discover(&query);
    assert_eq!(all.len(), 3);
    let link = all
        .iter()
        .find(|e| e.project.path_on_disk.ends_with("linked"))
        .unwrap();
    assert!(link.markers.iter().any(|m| m.kind == MarkerKind::GitFile));
    assert!(link.topology[0].linked_worktree);
    let sub = all
        .iter()
        .find(|e| e.project.path_on_disk.ends_with("nested"))
        .unwrap();
    assert_eq!(sub.source_kind, "existing_checkout_package");
    assert!(
        sub.containing_checkout
            .as_ref()
            .unwrap()
            .ends_with("project-a")
    );
    query.selection.include_cargo_cache = true;
    query.names = vec!["NESTED_PACK".into()];
    let found = discover(&query);
    assert_eq!(found.len(), 2);
    assert!(
        found
            .iter()
            .any(|e| e.cache_kind == Some(CargoCacheKind::RegistrySource))
    );
    query.authors = vec!["TESTER".into()];
    assert_eq!(discover(&query).len(), 4);
    query.names.clear();
    query.authors.clear();
    query.urls = vec!["https://example.org/home".into()];
    assert_eq!(discover(&query).len(), 2);
}

#[test]
fn unknown_repositories_and_malformed_manifests_do_not_look_clean() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    fs::write(root.join(".git"), "gitdir: missing").unwrap();
    fs::write(root.join("Cargo.toml"), "[").unwrap();
    let mut query = ProjectQuery::new(SourceSelection::resolve(None, false).unwrap());
    query.roots.push(root.into());
    let all = discover(&query);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].project.is_dirty, None);
    assert_eq!(all[0].project.is_ahead, None);
    query.no_upstream = true;
    assert_eq!(discover(&query), []);
}
