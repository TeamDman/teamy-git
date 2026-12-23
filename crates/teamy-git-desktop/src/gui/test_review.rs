use super::ReferenceViewer;
use super::ReviewWindowState;
use crate::domain::DiffSide;
use crate::domain::GitObjectId;
use crate::domain::LineRange;
use crate::operations::FilesPreviewOperation;
use crate::operations::FilesPreviewRequest;
use crate::operations::ReviewOpenOperation;
use crate::operations::ReviewOpenRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use std::fs;
use teamy_git_fixtures as fixtures;
use tempfile::TempDir;
pub(super) fn markdown_fixture(source: &str) -> (TempDir, ReviewWindowState) {
    markdown_change(None, source)
}

pub(super) fn markdown_change(
    original: Option<&str>,
    source: &str,
) -> (TempDir, ReviewWindowState) {
    source_change(original, source, ["a.md", "b.md"])
}

pub(super) fn source_change(
    original: Option<&str>,
    source: &str,
    names: [&str; 2],
) -> (TempDir, ReviewWindowState) {
    source_changes(original, source, &names)
}

pub(super) fn source_changes(
    original: Option<&str>,
    source: &str,
    names: &[&str],
) -> (TempDir, ReviewWindowState) {
    let dir = TempDir::new().unwrap();
    let repo = dir.path().join("repo");
    fs::create_dir(&repo).unwrap();
    fixtures::init(&repo);
    if let Some(text) = original {
        fs::write(repo.join(names[0]), text).unwrap();
    }
    let base = GitObjectId::parse(fixtures::commit(&repo)).unwrap();
    for name in names {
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

pub(super) fn reference_fixture(source: &str, citation: LineRange) -> ReferenceViewer {
    let (_tmp, state) = markdown_fixture(source);
    let report = FilesPreviewOperation::execute(
        &state.store,
        FilesPreviewRequest {
            side: DiffSide::Head,
            session_id: state.session.session_id,
            path: state.view.selected_file.unwrap(),
            link: None,
            repo: None,
            lines: Some(citation),
            context: None,
            syntax: true,
            if_revision: None,
        },
    )
    .unwrap();
    ReferenceViewer::new(report)
}
