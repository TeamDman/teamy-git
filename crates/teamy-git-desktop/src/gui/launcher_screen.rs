use super::FolderBaseline;
use super::FolderPairPicker;
use super::LauncherAction;
use super::PathSelection;
use super::ProjectPicker;
use super::PullPicker;
use super::RevisionPicker;
use super::Screen;
use super::SelectionList;
use super::SessionLauncherState;
use crate::domain::FolderRevision;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker;
use crate::operations::RepoBrowseOperation;
use crate::operations::RepoInspectOperation;
use crate::operations::WorkspaceOperation;
use crate::store::SessionStore;
use crate::window_ipc::LauncherOptions;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub(super) struct LauncherScreen {
    pub form: SessionLauncherState,
    pub search: String,
    pub show_archived: bool,
    pub picker: Option<(LauncherPicker, SelectionList)>,
    pub query: String,
}

impl LauncherScreen {
    pub fn configure(
        mut self,
        store: &SessionStore,
        options: LauncherOptions,
    ) -> eyre::Result<Screen> {
        let form = &mut self.form;
        let old_picker = self.picker.take();
        let new_inputs = options.changes_folder_inputs();
        form.form_error = None;
        if let Some(mode) = options.mode {
            form.mode = mode;
        }
        if matches!(form.mode, LauncherMode::Folders | LauncherMode::Jars)
            && (options.base.is_some() || options.head.is_some())
        {
            form.clear_pairs();
        }
        let explicit_session = options.session.is_some();
        if let Some(session) = options.session {
            form.advanced = true;
            form.session_id = session;
        }
        if options.pr.is_some() || options.merge_base.is_some() {
            eyre::ensure!(
                form.mode == LauncherMode::Commits,
                "--pr and --merge-base require commit mode"
            );
            form.advanced = true;
        }
        if let Some(pr) = options.pr {
            eyre::ensure!(pr > 0, "The PR number must be positive.");
            form.pr_number = pr.to_string();
        }
        if let Some(merge) = options.merge_base {
            form.merge_base = merge;
        }
        if let Some(path) = options.repo {
            eyre::ensure!(
                form.mode == LauncherMode::Commits,
                "Use --base and --head to compare folders or JARs"
            );
            form.repo_path = RepoBrowseOperation::input_path(&path);
        }
        if let Some(url) = options.url {
            eyre::ensure!(
                form.mode == LauncherMode::Github,
                "--url requires GitHub mode"
            );
            form.github_url = url;
        }
        form.fill_sides(options.base, options.head)?;
        form.configure_base(
            options.base_commit,
            options.base_prefix,
            options.tag_prefix,
            options.folder_prefix,
            options.clear_base_commit,
        )?;
        if options.swap {
            form.swap_sides()?;
        }
        eyre::ensure!(
            !options.all_jars || form.mode == LauncherMode::Jars,
            "--all-jars requires JAR mode."
        );
        eyre::ensure!(
            !options.all_sources || form.mode == LauncherMode::Folders,
            "--all-sources requires folder mode."
        );
        form.select_pairs(
            options.pair,
            &options.batch,
            options.all_sources || options.all_jars,
            options.clear_pair,
            match &old_picker {
                Some((_, SelectionList::Pairs(picker)))
                    if !new_inputs
                        && ((form.tag_prefixes().is_some() && picker.report.jars.is_none())
                            || (form.mode == LauncherMode::Jars
                                && picker.report.jars.is_some())) =>
                {
                    Some(&picker.report)
                }
                _ => None,
            },
        )?;
        eyre::ensure!(
            !explicit_session || !form.is_batch(),
            "Batches assign a stable ID to each review. Omit --session."
        );
        form.refresh(store);
        if let Some(picker) = options.picker {
            self.pick(picker)?;
            if let Some(query) = options.query {
                self.apply_query(query);
            }
        } else {
            eyre::ensure!(options.query.is_none(), "use --query with --picker");
        }
        Ok(Screen::Launcher(Box::new(self)))
    }

    fn apply_query(&mut self, query: String) {
        match &mut self.picker {
            Some((_, SelectionList::Revisions(picker))) => {
                picker.page.query = query;
                picker.page.filter();
            }
            Some((_, SelectionList::Pulls(picker))) => {
                picker.list.query = query;
                picker.filter();
            }
            Some((_, SelectionList::Folders(picker))) => {
                picker.list.query = query;
                picker.filter();
            }
            _ => self.query = query,
        }
    }

    fn pick(&mut self, target: LauncherPicker) -> eyre::Result<()> {
        let form = &self.form;
        let list = match (form.mode, target) {
            (LauncherMode::Folders | LauncherMode::Jars, LauncherPicker::Pairs) => {
                SelectionList::Pairs(
                    FolderPairPicker::new(form.pairs()?)
                        .with_selection(form.selected_pairs())
                        .with_tags(form.tag_prefixes().is_some()),
                )
            }
            (LauncherMode::Github, LauncherPicker::Pulls) => SelectionList::Pulls(
                PullPicker::load(form.github_repository()?, &form.github_url)?,
            ),
            (_, LauncherPicker::Projects | LauncherPicker::Workspace) => {
                let workspace = target == LauncherPicker::Workspace;
                let roots = if workspace {
                    form.workspace.search_roots()?
                } else {
                    Vec::new()
                };
                SelectionList::Projects(ProjectPicker::load(roots)?)
            }
            (
                LauncherMode::Commits,
                LauncherPicker::BaseRevision | LauncherPicker::HeadRevision,
            )
            | (LauncherMode::Folders, LauncherPicker::BaseRevision) => {
                let path = if form.mode == LauncherMode::Folders {
                    eyre::ensure!(
                        form.git_folder_base().is_some(),
                        "Choose a Git base first with --base-commit."
                    );
                    &form.base_folder
                } else {
                    &form.repo_path
                };
                eyre::ensure!(!path.trim().is_empty(), "Choose a repository first");
                let report = RepoInspectOperation::execute(
                    Path::new(path.trim()),
                    "HEAD",
                    RepoInspectOperation::PAGE_SIZE,
                )?;
                SelectionList::Revisions(Box::new(RevisionPicker::new(report)))
            }
            _ => SelectionList::Folders(Box::new(PathSelection::new(form, target)?.in_app()?)),
        };
        self.picker = Some((target, list));
        self.query.clear();
        Ok(())
    }

    pub(super) fn picker_kind(&self) -> Option<LauncherPicker> {
        self.picker.as_ref().map(|(kind, _)| *kind)
    }

    pub(super) fn selected_batch(&self) -> Vec<String> {
        if let Some((_, SelectionList::Pairs(picker))) = &self.picker {
            picker.checked.iter().cloned().collect()
        } else if self.form.is_batch() {
            self.form.selected_pairs().to_vec()
        } else {
            Vec::new()
        }
    }

    pub(super) fn selected_tag_pins(&self) -> Vec<FolderRevision> {
        if let Some((_, SelectionList::Pairs(picker))) = &self.picker
            && !picker.checked.is_empty()
        {
            return picker
                .report
                .pairs
                .iter()
                .filter(|p| {
                    picker.checked.contains(&p.name)
                        || p.source
                            .as_ref()
                            .is_some_and(|s| picker.checked.contains(s))
                })
                .filter_map(|p| p.base_git.clone())
                .collect();
        }
        self.form
            .selected_tags()
            .ok()
            .flatten()
            .map_or_else(Vec::new, |tags| tags.selected_pins().cloned().collect())
    }

    pub(super) fn matching_folder_pairs(&self) -> Option<usize> {
        if let Some((_, SelectionList::Pairs(picker))) = &self.picker {
            Some(picker.count(&self.query))
        } else {
            None
        }
    }

    pub(super) fn matching_pull_requests(&self) -> Option<usize> {
        if let Some((_, SelectionList::Pulls(picker))) = &self.picker {
            Some(picker.list.indices.len())
        } else {
            None
        }
    }

    pub(super) fn matching_jars(&self) -> Option<usize> {
        let (_, SelectionList::Folders(picker)) = self.picker.as_ref()? else {
            return None;
        };
        picker.matching_jars()
    }

    pub fn navigate(
        mut self,
        store: &SessionStore,
        action: LauncherAction,
    ) -> eyre::Result<Screen> {
        match action {
            LauncherAction::Root(path) => {
                self.form.mode = LauncherMode::Commits;
                self.form.repo_path = path;
                self.pick(LauncherPicker::Repository)?;
            }
            LauncherAction::Archive(id, archived) => {
                self.form.workspace = WorkspaceOperation::set_archived(store, &id, archived)?;
                self.form.workspace_error = None;
            }
            LauncherAction::RemoveRoot(path) => {
                self.form.workspace = WorkspaceOperation::remove(store, &[path])?;
                self.form.workspace_error = None;
                self.picker = None;
            }
            LauncherAction::Pick(target) => self.pick(target)?,
            LauncherAction::Choices(request) => self.choose(store, request)?,
            LauncherAction::Revisions(request) => self.revise(request)?,
            _ => {
                eyre::bail!("Expected a folder or history navigation action");
            }
        }
        Ok(Screen::Launcher(Box::new(self)))
    }

    pub fn accept(&mut self, target: LauncherPicker, value: String) {
        match target {
            LauncherPicker::Projects | LauncherPicker::Workspace => {
                self.form.repo_path = value;
                self.form.mode = LauncherMode::Commits;
            }
            LauncherPicker::Pulls => self.form.github_url = value,
            // Folder pairs, including singletons, are accepted by accept_pairs.
            LauncherPicker::WorkspaceFolder | LauncherPicker::Pairs => return,
            LauncherPicker::Repository => self.form.repo_path = value,
            LauncherPicker::BaseJar | LauncherPicker::HeadJar => {
                self.form.jar_pairs.clear();
                if target == LauncherPicker::BaseJar {
                    self.form.base_jar = value;
                } else {
                    self.form.head_jar = value;
                }
            }
            LauncherPicker::BaseFolder | LauncherPicker::HeadFolder => {
                self.form.clear_pairs();
                if target == LauncherPicker::BaseFolder {
                    self.form.base_folder = value;
                } else {
                    self.form.head_folder = value;
                }
            }
            LauncherPicker::BaseRevision if self.form.git_folder_base().is_some() => {
                self.form.switch_baseline(FolderBaseline::Revision(value));
            }
            LauncherPicker::BaseRevision => self.form.base = value,
            LauncherPicker::HeadRevision => self.form.head = value,
        }
        self.picker = None;
    }
}
