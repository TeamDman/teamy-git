use crate::store::SessionStore;
use crate::store::StoredWorkspace;
use std::path::Path;
use std::path::PathBuf;
use std::path::{self};
use teamy_git_projects::ProjectQuery;
use teamy_git_projects::normalized_metadata_path;

#[derive(Debug)]
pub struct WorkspaceOperation;

impl WorkspaceOperation {
    /// Validate the entire batch before saving anything. Set-like edits run
    /// under the store lock, so concurrent additions cannot overwrite each other.
    /// # Errors
    /// Fails on missing, non-directory, invalid or unreadable roots and store errors.
    pub fn add(store: &SessionStore, roots: &[String]) -> eyre::Result<StoredWorkspace> {
        let paths = Self::absolute(roots)?;
        for path in &paths {
            ProjectQuery::validate_root(Path::new(path))?;
        }
        Ok(store.edit_workspace(|current| {
            for path in paths {
                let key = normalized_metadata_path(Path::new(&path));
                if !current
                    .iter()
                    .any(|p| normalized_metadata_path(Path::new(p)) == key)
                {
                    current.push(path);
                }
            }
        })?)
    }

    /// Forget references only. A disconnected drive or missing folder can
    /// still be removed from the workspace.
    /// # Errors
    /// Fails for invalid input or an unreadable or unwritable workspace file.
    pub fn remove(store: &SessionStore, roots: &[String]) -> eyre::Result<StoredWorkspace> {
        let paths = Self::absolute(roots)?;
        let keys: Vec<_> = paths
            .iter()
            .map(|p| normalized_metadata_path(Path::new(p)))
            .collect();
        Ok(store.edit_workspace(|current| {
            current.retain(|path| !keys.contains(&normalized_metadata_path(Path::new(path))));
        })?)
    }

    fn absolute(roots: &[String]) -> eyre::Result<Vec<String>> {
        eyre::ensure!(!roots.is_empty(), "supply at least one --root");
        roots
            .iter()
            .map(|path| {
                eyre::ensure!(
                    !path.trim().is_empty() && !path.contains(['\0', '\n', '\r']),
                    "invalid workspace path"
                );
                path::absolute(path)?
                    .into_os_string()
                    .into_string()
                    .map_err(|s| eyre::eyre!("workspace path is not UTF-8: {s:?}"))
            })
            .collect()
    }

    /// # Errors
    /// Validates the requested scope without changing the saved workspace.
    pub fn roots(
        store: &SessionStore,
        workspace: bool,
        explicit: Vec<String>,
    ) -> eyre::Result<Vec<PathBuf>> {
        if workspace {
            eyre::ensure!(explicit.is_empty(), "use either --workspace or --root");
            store.workspace()?.search_roots()
        } else {
            Ok(explicit.into_iter().map(PathBuf::from).collect())
        }
    }
}
