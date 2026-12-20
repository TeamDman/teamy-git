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
        let (_, SelectionList::Folders(picker)) = self.picker.as_ref()? else {
            return None;
        };
        Some(Box::new(picker.snapshot()))
    }

    pub(super) fn choose(
        &mut self,
        store: &SessionStore,
        request: ChoiceRequest,
    ) -> eyre::Result<()> {
        let Some((target, SelectionList::Folders(picker))) = &mut self.picker else {
            eyre::bail!("Open a folder or JAR picker with window launcher first.");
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
        if request.action == ChoiceAction::Dismiss {
            self.picker = None;
            return Ok(());
        }
        ensure!(
            request.action != ChoiceAction::UseCurrent || request.to.is_none(),
            "Use --action choose with --to, or omit --to to accept the current folder."
        );
        let target = *target;
        if let Some(value) = picker.apply(request)? {
            if target == LauncherPicker::WorkspaceFolder {
                self.form.workspace = WorkspaceOperation::add(store, &[value])?;
                self.form.workspace_error = None;
                self.picker = None;
            } else {
                self.accept(target, value);
            }
        }
        Ok(())
    }
}
