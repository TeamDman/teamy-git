use super::ReviewWindowState;
use crate::domain::GitObjectId;
use crate::operations::ReviewOpenOperation;
use crate::operations::ReviewOpenRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use std::fs;
use teamy_git_fixtures as fixtures;
use tempfile::TempDir;
pub(super) fn markdown_fixture(source: &str) -> (TempDir, ReviewWindowState) {
    let dir = TempDir::new().unwrap();
    let repo = dir.path().join("repo");
    fs::create_dir(&repo).unwrap();
    fixtures::init(&repo);
    let base = GitObjectId::parse(fixtures::commit(&repo)).unwrap();
    for name in ["a.md", "b.md"] {
        fs::write(repo.join(name), source).unwrap();
    }
    let head = GitObjectId::parse(fixtures::commit(&repo)).unwrap();
    let store = SessionStore::new(AppHome(dir.path().join("home")));
    let opened = ReviewOpenOperation::execute(
        &store,
        ReviewOpenRequest {
            repo_path: repo,
            base,
            head,
            merge_base: None,
            remote_url: None,
            pr_number: None,
            session_id: None,
            view_id: None,
        },
    )
    .unwrap();
    let state = ReviewWindowState::load(store, opened.session_id, opened.view_id).unwrap();
    (dir, state)
}
