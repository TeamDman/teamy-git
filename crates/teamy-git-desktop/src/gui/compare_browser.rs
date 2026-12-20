use super::ComparePicker;
use super::CompareResults;
use super::PendingScreen;
use super::ReviewChoices;
use super::ReviewWindowState;
use super::Screen;
use crate::domain::ClassSelection;
use crate::domain::MethodKey;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::store::SessionStore;
use crate::window_ipc::CompareAction as Action;
use crate::window_ipc::ComparePickerSnapshot;
use crate::window_ipc::ReviewIdentity;
use eframe::egui::Context;

#[derive(Debug, Default)]
pub(super) struct CompareBrowser {
    pub picker: Option<Box<ComparePicker>>,
    pub error: Option<String>,
    last: Option<Action>,
}

impl CompareBrowser {
    pub fn snapshot(&self) -> Option<ComparePickerSnapshot> {
        self.picker.as_deref().map(ComparePicker::snapshot)
    }

    pub fn dismiss(&mut self) {
        if let Some(picker) = self.picker.take() {
            self.last = Some(picker.resume());
        }
        self.error = None;
    }

    pub fn start(
        &mut self,
        ctx: &Context,
        store: &SessionStore,
        action: Action,
        active: Option<ReviewIdentity>,
    ) -> eyre::Result<Option<PendingScreen>> {
        let previous = self
            .picker
            .as_deref()
            .map(ComparePicker::resume)
            .or_else(|| self.last.clone());
        let last_ids = match &previous {
            Some(Action::Choose { sessions, .. } | Action::Run { sessions, .. }) => {
                sessions.clone()
            }
            _ => active.iter().map(|a| a.session_id.clone()).collect(),
        };
        let resume = action == Action::Resume;
        let action = if resume {
            previous.unwrap_or_else(|| Action::Choose {
                sessions: last_ids.clone(),
                query: String::new(),
            })
        } else {
            action
        };
        let store = store.clone();
        let ctx = ctx.clone();
        self.error = None;
        Ok(Some(match action {
            Action::Resume => unreachable!("already resolved"),
            Action::Methods(action) => return self.methods(ctx, store, action),
            Action::Variants(select) => return self.variants(ctx, store, select),
            Action::Dismiss => {
                self.dismiss();
                return Ok(None);
            }
            Action::Choose {
                mut sessions,
                query,
            } => {
                if sessions.is_empty() {
                    sessions = last_ids;
                }
                PendingScreen::start(ctx, "Loading reviews…", None, move || {
                    let choices = ReviewChoices::load(&store, sessions, query)?;
                    Ok(Screen::Compare(Box::new(ComparePicker::Choose(choices))))
                })
            }
            Action::Run {
                mut sessions,
                filter,
                path,
            } => {
                if sessions.is_empty() {
                    sessions = last_ids;
                }
                PendingScreen::start(ctx, "Comparing changes…", None, move || {
                    let results = CompareResults::load(
                        &store,
                        &sessions,
                        filter,
                        path.as_ref(),
                        active.as_ref(),
                        resume,
                    )?;
                    Ok(Screen::Compare(Box::new(ComparePicker::Results(results))))
                })
            }
            Action::Open {
                session,
                path,
                expected_view_revision,
            } => self.visit(ctx, store, &session, path, expected_view_revision, None)?,
        }))
    }

    pub(super) fn visit(
        &self,
        ctx: Context,
        store: SessionStore,
        session: &SessionId,
        path: RepoRelativePath,
        revision: Revision,
        method: Option<MethodKey>,
    ) -> eyre::Result<PendingScreen> {
        let Some(ComparePicker::Results(results)) = self.picker.as_deref() else {
            eyre::bail!("Compare reviews before opening a version.");
        };
        let (target, comparison) = results.target(session, &path, revision)?;
        Ok(PendingScreen::start(
            ctx,
            "Opening version…",
            None,
            move || {
                let mut state = ReviewWindowState::load(store, target.session_id, target.view_id)?;
                eyre::ensure!(
                    state.session.comparison == comparison,
                    "The saved comparison changed. Refresh the results with Ctrl+R."
                );
                state.select_file(path, Some(revision))?;
                if method.is_some() {
                    state.select_class(&ClassSelection {
                        method,
                        ..ClassSelection::default()
                    })?;
                }
                Ok(Screen::Review(Box::new(state)))
            },
        ))
    }
}
