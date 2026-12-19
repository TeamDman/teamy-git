use super::CURRENT_SCHEMA_VERSION;
use super::FileLockGuard;
use super::SessionStore;
use super::StoreError;
use facet::Facet;
use std::collections::BTreeSet;
use std::path::Path;
use std::path::PathBuf;
use teamy_git_projects::normalized_metadata_path;

/// The local workspace contains only folder references. No files or Git
/// objects under those folders are created, moved or deleted.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct StoredWorkspace {
    pub schema_version: u32,
    pub roots: Vec<String>,
}

impl Default for StoredWorkspace {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            roots: Vec::new(),
        }
    }
}

impl StoredWorkspace {
    fn validate(&self) -> Result<(), StoreError> {
        let mut keys = BTreeSet::new();
        for root in &self.roots {
            let path = Path::new(root);
            if !path.is_absolute()
                || root.contains(['\0', '\r', '\n'])
                || !keys.insert(normalized_metadata_path(path))
            {
                return Err(StoreError::invalid(format!(
                    "invalid or duplicate workspace root {root:?}"
                )));
            }
        }
        Ok(())
    }

    /// # Errors
    /// An explicitly empty workspace must never fall through to global discovery.
    pub fn search_roots(&self) -> eyre::Result<Vec<PathBuf>> {
        eyre::ensure!(
            !self.roots.is_empty(),
            "Workspace is empty. Add a folder with teamy-git workspace add --root <path>."
        );
        Ok(self.roots.iter().map(PathBuf::from).collect())
    }
}

impl SessionStore {
    fn workspace_path(&self) -> PathBuf {
        self.app_home().0.join("workspace.json")
    }

    /// # Errors
    /// Reports unreadable, malformed or unsupported workspace files.
    pub fn workspace(&self) -> Result<StoredWorkspace, StoreError> {
        let workspace: StoredWorkspace =
            match Self::read(&self.workspace_path(), "workspace", "default") {
                Ok(record) => record,
                Err(StoreError::NotFound { .. }) => return Ok(StoredWorkspace::default()),
                Err(e) => return Err(e),
            };
        workspace.validate()?;
        Ok(workspace)
    }

    pub(crate) fn edit_workspace(
        &self,
        edit: impl FnOnce(&mut Vec<String>),
    ) -> Result<StoredWorkspace, StoreError> {
        let path = self.workspace_path();
        let _guard = FileLockGuard::acquire_exclusive(&path.with_extension("lock"))?;
        let mut workspace = self.workspace()?;
        let prior = workspace.roots.clone();
        edit(&mut workspace.roots);
        workspace.validate()?;
        if workspace.roots != prior {
            Self::save(&path, &workspace)?;
        }
        Ok(workspace)
    }
}
