use super::LauncherScreen;
use super::SelectionList;
use crate::domain::ChoiceAction;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker;
use crate::operations::WorkspaceOperation;
use crate::store::SessionStore;
use crate::window_ipc::ChoiceRequest;
use crate::window_ipc::ChoiceSnapshot;
use crate::window_ipc::PathFormSnapshot;
use eyre::OptionExt;
use eyre::ensure;

impl LauncherScreen {
    pub fn path_form(&self) -> Option<Box<PathFormSnapshot>> {
        let (base, head) = match self.form.mode {
            LauncherMode::Folders => (&self.form.base_folder, &self.form.head_folder),
            LauncherMode::Jars => (&self.form.base_jar, &self.form.head_jar),
            _ => return None,
        };
        Some(Box::new(PathFormSnapshot {
            base: base.clone(),
            head: head.clone(),
        }))
    }

    pub fn choice_snapshot(&self) -> Option<Box<ChoiceSnapshot>> {
        let (_, list) = self.picker.as_ref()?;
        let snapshot = match list {
            SelectionList::Folders(picker) => picker.snapshot(),
            SelectionList::Pulls(picker) => picker.snapshot(),
            _ => return None,
        };
        Some(Box::new(snapshot))
    }

    /// Resolve a PR against the actual list. A rejected request leaves the
    /// list intact, and a failed download leaves the chosen row available.
    pub(super) fn prepare_pull(&mut self, request: &ChoiceRequest) -> eyre::Result<()> {
        let Some((_, SelectionList::Pulls(picker))) = &mut self.picker else {
            eyre::bail!("Open the GitHub pull request list first.");
        };
        let mut selection = picker.clone();
        selection.apply(request)?;
        let link = selection
            .current_link()
            .ok_or_eyre("No pull request matches this filter.")?;
        self.form.github_url = link.url();
        *picker = selection;
        Ok(())
    }

    pub(super) fn choose(
        &mut self,
        store: &SessionStore,
        request: ChoiceRequest,
    ) -> eyre::Result<()> {
        let Some((target, list)) = &mut self.picker else {
            eyre::bail!("Open a picker with window launcher first.");
        };
        if matches!(
            request.action,
            ChoiceAction::Dismiss | ChoiceAction::Up | ChoiceAction::Back
        ) {
            ensure!(
                request.to.is_none() && request.query.is_none() && request.path.is_none(),
                "Omit --to, --query and --path with --action dismiss, up or back."
            );
        }
        ensure!(
            request.action != ChoiceAction::Native,
            "The Windows picker requires a native Teamy Git window. Use --path to browse here."
        );
        if request.action == ChoiceAction::Dismiss {
            self.picker = None;
            return Ok(());
        }
        if let SelectionList::Pulls(picker) = list {
            if request.action == ChoiceAction::Back {
                self.picker = None;
                return Ok(());
            }
            if request.action == ChoiceAction::More {
                ensure!(
                    request.to.is_none() && request.path.is_none() && request.query.is_none(),
                    "Load more separately from changing the filter or selection."
                );
                return picker.next_page();
            }
            return picker.apply(&request);
        }
        let SelectionList::Folders(picker) = list else {
            eyre::bail!("Use window choices with a folder, JAR or GitHub picker.");
        };
        ensure!(
            request.action != ChoiceAction::More,
            "Use more with a GitHub picker."
        );
        ensure!(
            request.action != ChoiceAction::UseCurrent || request.to.is_none(),
            "Use --action choose with --to, or omit --to to accept the current folder."
        );
        let target = *target;
        let chosen = picker.apply(request)?;
        self.apply_path(store, target, chosen)
    }

    pub(super) fn apply_path(
        &mut self,
        store: &SessionStore,
        target: LauncherPicker,
        chosen: Option<String>,
    ) -> eyre::Result<()> {
        let Some(value) = chosen else {
            return Ok(());
        };
        if target == LauncherPicker::WorkspaceFolder {
            self.form.workspace = WorkspaceOperation::add(store, &[value])?;
            self.form.workspace_error = None;
            self.picker = None;
        } else {
            self.accept(target, value);
        }
        self.form.form_error = None;
        Ok(())
    }
}
