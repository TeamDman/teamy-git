use super::LauncherAction;
use super::Screen;
use super::SelectionList;
use super::SessionLauncherState;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker;
use crate::operations::RepoBrowseOperation;
use crate::operations::RepoInspectOperation;
use crate::store::SessionStore;
use crate::window_ipc::LauncherOptions;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub(super) struct LauncherScreen {
    pub form: SessionLauncherState,
    pub search: String,
    pub picker: Option<(LauncherPicker, SelectionList)>,
    pub query: String,
    pub location: String,
}

impl LauncherScreen {
    pub fn configure(
        mut self,
        store: &SessionStore,
        options: LauncherOptions,
    ) -> eyre::Result<Screen> {
        let form = &mut self.form;
        self.picker = None;
        form.form_error = None;
        if let Some(mode) = options.mode {
            form.mode = mode;
        }
        if let Some(path) = options.repo {
            eyre::ensure!(
                form.mode == LauncherMode::Commits,
                "Use --base and --head to compare folders"
            );
            form.repo_path = path;
        }
        let (base, head) = match form.mode {
            LauncherMode::Commits => (&mut form.base, &mut form.head),
            LauncherMode::Folders => (&mut form.base_folder, &mut form.head_folder),
        };
        if let Some(value) = options.base {
            *base = value;
        }
        if let Some(value) = options.head {
            *head = value;
        }
        form.refresh(store);
        if let Some(picker) = options.picker {
            self.pick(picker)?;
        }
        Ok(Screen::Launcher(Box::new(self)))
    }

    fn pick(&mut self, target: LauncherPicker) -> eyre::Result<()> {
        let form = &self.form;
        let list = match (form.mode, target) {
            (
                LauncherMode::Commits,
                LauncherPicker::BaseRevision | LauncherPicker::HeadRevision,
            ) => {
                eyre::ensure!(
                    !form.repo_path.trim().is_empty(),
                    "Choose a repository first"
                );
                let report = RepoInspectOperation::execute(
                    Path::new(form.repo_path.trim()),
                    "HEAD",
                    RepoInspectOperation::PAGE_SIZE,
                )?;
                SelectionList::Revisions(report)
            }
            (LauncherMode::Commits, LauncherPicker::Repository)
            | (LauncherMode::Folders, LauncherPicker::BaseFolder | LauncherPicker::HeadFolder) => {
                let path = match target {
                    LauncherPicker::BaseFolder => &form.base_folder,
                    LauncherPicker::HeadFolder => &form.head_folder,
                    _ => &form.repo_path,
                };
                Self::folder_list(path.trim())?
            }
            _ => {
                eyre::bail!("Choose a picker that matches the comparison mode");
            }
        };
        if let SelectionList::Folders(data) = &list {
            self.location.clone_from(&data.path);
        }
        self.picker = Some((target, list));
        self.query.clear();
        Ok(())
    }

    fn folder_list(path: &str) -> eyre::Result<SelectionList> {
        let path = if path.is_empty() { "." } else { path };
        Ok(SelectionList::Folders(RepoBrowseOperation::execute(
            Path::new(path),
        )?))
    }

    pub fn navigate(mut self, action: LauncherAction) -> eyre::Result<Screen> {
        match action {
            LauncherAction::Pick(target) => self.pick(target)?,
            LauncherAction::Browse(path) => {
                let target = self
                    .picker
                    .as_ref()
                    .ok_or_else(|| eyre::eyre!("No open picker"))?
                    .0;
                let folders = Self::folder_list(path.trim())?;
                if let SelectionList::Folders(data) = &folders {
                    self.location.clone_from(&data.path);
                }
                self.picker = Some((target, folders));
                self.query.clear();
            }
            LauncherAction::More => {
                if let Some((_, SelectionList::Revisions(history))) = &mut self.picker
                    && let Some(next) = &history.next
                {
                    let mut more = RepoInspectOperation::execute(
                        Path::new(&history.repo_path),
                        next.as_str(),
                        RepoInspectOperation::PAGE_SIZE,
                    )?;
                    history.commits.append(&mut more.commits);
                    history.next = more.next;
                }
            }
            _ => {
                eyre::bail!("Expected a folder or history navigation action");
            }
        }
        Ok(Screen::Launcher(Box::new(self)))
    }

    pub fn accept(&mut self, target: LauncherPicker, value: String) {
        match target {
            LauncherPicker::Repository => self.form.repo_path = value,
            LauncherPicker::BaseFolder => self.form.base_folder = value,
            LauncherPicker::HeadFolder => self.form.head_folder = value,
            LauncherPicker::BaseRevision => self.form.base = value,
            LauncherPicker::HeadRevision => self.form.head = value,
        }
        self.picker = None;
    }
}
