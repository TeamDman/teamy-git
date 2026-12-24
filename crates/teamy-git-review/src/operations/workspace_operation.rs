use super::SessionListEntry;
use super::SessionListOperation;
use crate::domain::SessionId;
use crate::store::SessionStore;
use crate::store::StoredWorkspace;
use chrono::DateTime;
use std::cmp::Reverse;
use std::collections::BTreeSet;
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

    /// Merge explicitly saved paths with recent folder review inputs, without probing the drives.
    #[must_use]
    pub fn recent_paths(workspace: &StoredWorkspace, sessions: &[SessionListEntry]) -> Vec<String> {
        let mut seen: BTreeSet<_> = workspace
            .hidden_recent_folders
            .iter()
            .map(|path| normalized_metadata_path(Path::new(path)))
            .collect();
        let mut ordered: Vec<_> = sessions.iter().collect();
        ordered.sort_by_cached_key(|entry| {
            (
                Reverse(DateTime::parse_from_rfc3339(&entry.updated_at).ok()),
                Reverse(entry.updated_at.clone()),
                entry.session_id.clone(),
            )
        });
        workspace
            .recent_folders
            .iter()
            .map(String::as_str)
            .chain(
                ordered
                    .into_iter()
                    .filter_map(|entry| entry.source.folders.as_ref())
                    .flat_map(|pair| {
                        [
                            pair.base_git.is_none().then_some(pair.base.as_str()),
                            Some(pair.head.as_str()),
                        ]
                    })
                    .flatten(),
            )
            .filter(|p| {
                Path::new(p).is_absolute() && seen.insert(normalized_metadata_path(Path::new(p)))
            })
            .map(str::to_owned)
            .collect()
    }

    /// # Errors
    /// Propagates saved workspace or session read errors.
    pub fn recent_list(store: &SessionStore) -> eyre::Result<Vec<String>> {
        Ok(Self::recent_paths(
            &store.workspace()?,
            &SessionListOperation::execute(store)?.sessions,
        ))
    }

    /// # Errors
    /// Rejects invalid or non-directory paths before updating the list.
    pub fn recent_add(store: &SessionStore, paths: &[String]) -> eyre::Result<Vec<String>> {
        let paths = Self::absolute(paths)?;
        for path in &paths {
            ProjectQuery::validate_root(Path::new(path))?;
        }
        store.edit_workspace_metadata(|workspace| {
            for path in paths.into_iter().rev() {
                let key = normalized_metadata_path(Path::new(&path));
                workspace
                    .recent_folders
                    .retain(|old| normalized_metadata_path(Path::new(old)) != key);
                workspace
                    .hidden_recent_folders
                    .retain(|old| normalized_metadata_path(Path::new(old)) != key);
                workspace.recent_folders.insert(0, path);
            }
        })?;
        Self::recent_list(store)
    }

    /// # Errors
    /// Rejects invalid paths; missing folders can still be forgotten.
    pub fn recent_remove(store: &SessionStore, paths: &[String]) -> eyre::Result<Vec<String>> {
        let paths = Self::absolute(paths)?;
        store.edit_workspace_metadata(|workspace| {
            for path in paths {
                let key = normalized_metadata_path(Path::new(&path));
                workspace
                    .recent_folders
                    .retain(|old| normalized_metadata_path(Path::new(old)) != key);
                if !workspace
                    .hidden_recent_folders
                    .iter()
                    .any(|old| normalized_metadata_path(Path::new(old)) == key)
                {
                    workspace.hidden_recent_folders.push(path);
                }
            }
        })?;
        Self::recent_list(store)
    }

    /// # Errors
    /// Rejects an unknown session and propagates local metadata write errors.
    pub fn set_archived(
        store: &SessionStore,
        id: &SessionId,
        archived: bool,
    ) -> eyre::Result<StoredWorkspace> {
        store.load_session(id)?;
        Ok(store.edit_workspace_metadata(|workspace| {
            workspace.archived_reviews.retain(|old| old != id.as_str());
            if archived {
                workspace.archived_reviews.push(id.to_string());
            }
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
