use super::LauncherAction;
use super::LauncherScreen;
use super::PathSelection;
use super::PendingScreen;
use super::Screen;
use super::SelectionList;
use super::windows_picker;
use crate::domain::ChoiceAction;
use crate::store::SessionStore;
use eframe::egui::Context;
use eyre::OptionExt;
use eyre::WrapErr;
use std::num::NonZeroIsize;
use std::thread;
use tokio::sync::oneshot;

impl LauncherScreen {
    /// A field button starts at its path. The Windows button inside a picker
    /// starts at the location the user has already navigated to.
    pub(super) fn start_dialog(
        &self,
        action: &LauncherAction,
        ctx: &Context,
        owner: Option<NonZeroIsize>,
        store: SessionStore,
    ) -> eyre::Result<PendingScreen> {
        let owner = owner.ok_or_eyre(
            "Windows dialogs require a native Teamy Git window. Use --path or --to in a headless picker.",
        )?;
        let (target, selection) = match action {
            LauncherAction::Browse(target) => (*target, PathSelection::new(&self.form, *target)?),
            LauncherAction::Choices(request) if request.action == ChoiceAction::Native => {
                eyre::ensure!(
                    request.path.is_none() && request.query.is_none() && request.to.is_none(),
                    "Navigate first, then use --action native on its own."
                );
                let Some((target, SelectionList::Folders(picker))) = &self.picker else {
                    eyre::bail!("Open a folder or JAR picker before using --action native.");
                };
                (
                    *target,
                    PathSelection::new(&self.form, *target)?.at_folder(&picker.report.path),
                )
            }
            _ => {
                eyre::bail!("Choose a path field first.");
            }
        };
        let mut launcher = self.clone();
        let (tx, rx) = oneshot::channel();
        // Dedicated STA, never a reused runtime thread. Release the modal
        // shell dialog and all COM objects before returning to the launcher.
        thread::Builder::new()
            .name("teamy-git-windows-picker".into())
            .spawn(move || {
                let result = windows_picker::choose(owner, &selection)
                    .map_err(|err| {
                        eyre::eyre!("Windows could not complete the selection. Try In app. {err}")
                    })
                    .and_then(|path| launcher.apply_path(&store, target, path))
                    .map(|()| Screen::Launcher(Box::new(launcher)));
                let _ = tx.send(result);
            })
            .wrap_err("Could not start the Windows picker. Try In app.")?;
        let mut pending = PendingScreen::start_async(
            ctx.clone(),
            "Choosing a path in Windows…",
            None,
            async move { rx.await? },
        );
        pending.modal = true;
        Ok(pending)
    }
}
