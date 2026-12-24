use crate::operations::SessionListEntry;
use facet::Facet;
use std::path::Path;
use std::path::PathBuf;

/// Flattened, Facet-reflected table row for repositories discovered under Workspace folders.
#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub(super) struct TeamyGitWorkspaceRepoRow {
    pub name: String,
    pub parent_folder: String,
    pub path: PathBuf,
    pub review_count: usize,
}

impl TeamyGitWorkspaceRepoRow {
    pub(super) fn from_path(path: String, sessions: &[SessionListEntry]) -> Self {
        let path_ref = Path::new(&path);
        let name = path_ref
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or(&path)
            .to_owned();
        let parent_folder = path_ref
            .parent()
            .map_or_else(|| "—".to_owned(), |parent| parent.display().to_string());
        let review_count = sessions
            .iter()
            .filter(|session| session.source.repo_path == path)
            .count();
        Self {
            name,
            parent_folder,
            path: PathBuf::from(path),
            review_count,
        }
    }
}
