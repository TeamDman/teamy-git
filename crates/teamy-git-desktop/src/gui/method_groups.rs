use super::CompareBrowser;
use super::ComparedMethods;
use super::PendingScreen;
use super::Screen;
use crate::operations::SessionMethodsOperation;
use crate::store::SessionStore;
use crate::window_ipc::CompareMethodsAction as Action;
use eframe::egui::Context;

impl CompareBrowser {
    pub(super) fn install_methods(&mut self, methods: Box<ComparedMethods>) -> eyre::Result<()> {
        let results = self.results_mut()?;
        let report = &methods.report;
        eyre::ensure!(
            results.selected().is_some_and(|p| p.path == report.path)
                && report.targets.len() == results.report.sessions.len()
                && report
                    .targets
                    .iter()
                    .zip(&results.report.sessions)
                    .all(|(current, pin)| current.session_id == pin.session_id
                        && current.comparison == pin.comparison),
            "The comparison changed while reading methods. Refresh the results with Ctrl+R."
        );
        results.methods = Some(methods);
        self.error = None;
        Ok(())
    }

    pub(super) fn methods(
        &mut self,
        ctx: Context,
        store: SessionStore,
        action: Action,
    ) -> eyre::Result<Option<PendingScreen>> {
        let results = self.results_mut()?;
        eyre::ensure!(
            results.viewer.is_none(),
            "Close the version diff before comparing methods."
        );
        match action {
            Action::Show {
                path,
                method,
                query,
                coverage,
            } => {
                let selected = results
                    .selected()
                    .ok_or_else(|| eyre::eyre!("Select a class in Compare reviews."))?;
                eyre::ensure!(
                    path.as_ref().is_none_or(|p| *p == selected.path),
                    "The selected class changed. Select it with window compare."
                );
                let entry = selected.path.clone();
                if let Some(groups) = results.methods.as_deref_mut() {
                    groups.select(query, coverage, method.as_ref())?;
                    return Ok(None);
                }
                let ids = results.ids();
                Ok(Some(PendingScreen::start(
                    ctx,
                    "Comparing changed methods…",
                    None,
                    move || {
                        let report = SessionMethodsOperation::load(&store, &ids, &entry)?;
                        Ok(Screen::Methods(Box::new(ComparedMethods::new(
                            report,
                            query,
                            coverage,
                            method.as_ref(),
                        )?)))
                    },
                )))
            }
            Action::Dismiss => {
                eyre::ensure!(
                    results.methods.take().is_some(),
                    "No method comparison is open."
                );
                results.focus = true;
                Ok(None)
            }
            Action::Open {
                session,
                path,
                method,
                expected_view_revision,
            } => {
                let selected = results
                    .methods
                    .as_deref()
                    .and_then(ComparedMethods::selected)
                    .ok_or_else(|| {
                        eyre::eyre!("Select an overload with window compare-methods first.")
                    })?;
                eyre::ensure!(
                    selected.method == method,
                    "The selected method changed. Check its name and descriptor."
                );
                eyre::ensure!(
                    selected.change_in(&session).is_some(),
                    "The selected method has no recorded change in this review."
                );
                self.visit(
                    ctx,
                    store,
                    &session,
                    path,
                    expected_view_revision,
                    Some(method),
                )
                .map(Some)
            }
        }
    }
}
