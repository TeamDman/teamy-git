use super::FolderPicker;
use super::SessionLauncherState;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker as Picker;
use crate::operations::RepoBrowseOperation;
use std::path::Path;
use std::path::PathBuf;
use std::path::absolute;

/// Both pickers start in the same location. Resolve paths off the UI thread,
/// since even a metadata check may involve a disconnected drive.
#[derive(Debug)]
pub(super) struct PathSelection {
    pub title: &'static str,
    pub jar: bool,
    initial: String,
    sibling: bool,
}

impl PathSelection {
    pub fn new(form: &SessionLauncherState, target: Picker) -> eyre::Result<Self> {
        let (title, value, other) = match (form.mode, target) {
            (_, Picker::WorkspaceFolder) => ("Add a workspace folder", &form.repo_path, None),
            (LauncherMode::Commits, Picker::Repository) => {
                ("Choose a repository", &form.repo_path, None)
            }
            (LauncherMode::Folders, Picker::BaseFolder) if form.has_git_base() => {
                ("Choose a base repository", &form.base_folder, None)
            }
            (LauncherMode::Folders, Picker::BaseFolder) => (
                "Choose the original folder",
                &form.base_folder,
                Some(&form.head_folder),
            ),
            (LauncherMode::Folders, Picker::HeadFolder) if form.tag_prefixes().is_some() => (
                "Choose the parent of the version folders",
                &form.head_folder,
                None,
            ),
            (LauncherMode::Folders, Picker::HeadFolder) => (
                "Choose the updated folder",
                &form.head_folder,
                (!form.has_git_base()).then_some(&form.base_folder),
            ),
            (LauncherMode::Jars, Picker::BaseJar) => (
                "Choose the original JAR",
                &form.base_jar,
                Some(&form.head_jar),
            ),
            (LauncherMode::Jars, Picker::HeadJar) => (
                "Choose the updated JAR",
                &form.head_jar,
                Some(&form.base_jar),
            ),
            _ => {
                eyre::bail!("Choose a path picker that matches the comparison mode.");
            }
        };
        let sibling = value.trim().is_empty() && other.is_some();
        let initial = if sibling {
            other.unwrap_or(value)
        } else {
            value
        };
        Ok(Self {
            title,
            jar: matches!(target, Picker::BaseJar | Picker::HeadJar),
            initial: RepoBrowseOperation::input_path(initial.trim()),
            sibling,
        })
    }

    #[cfg(windows)]
    pub fn at_folder(mut self, folder: &str) -> Self {
        folder.clone_into(&mut self.initial);
        self.sibling = false;
        self
    }

    fn start(&self) -> Option<PathBuf> {
        if self.initial.is_empty() {
            return None;
        }
        let path = absolute(&self.initial).ok()?;
        let start = if self.sibling {
            path.parent().unwrap_or(&path)
        } else {
            &path
        };
        if self.jar && !self.sibling && RepoBrowseOperation::is_jar(start) && start.is_file() {
            return Some(path);
        }
        start
            .ancestors()
            .find(|p| !p.to_string_lossy().contains('*') && p.is_dir())
            .map(Path::to_owned)
    }

    #[cfg(windows)]
    pub fn start_dir(&self) -> Option<PathBuf> {
        let path = self.start()?;
        if self.jar && path.is_file() {
            return path.parent().map(Path::to_owned);
        }
        Some(path)
    }

    pub fn in_app(&self) -> eyre::Result<FolderPicker> {
        let path = self.start();
        FolderPicker::load(path.as_deref().unwrap_or(Path::new(".")), self.jar)
            .map_err(|error| eyre::eyre!("{} — {error}", self.title))
    }
}
