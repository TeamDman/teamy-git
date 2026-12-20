use super::PendingScreen;
use super::ReviewWindowState;
use super::Screen;
use super::SessionLauncherState;
use crate::operations::JarStage;
use crate::operations::ReviewJarsOperation;
use crate::store::SessionStore;
use crate::window_ipc::WindowRpcResponse;
use eframe::egui::Context;
use eframe::egui::Key;
use eframe::egui::Modifiers;
use eframe::egui::Ui;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::MutexGuard;
use std::sync::PoisonError;
use teamy_cancellation::CancellationScope;
use teamy_cancellation::CancellationToken;
use tokio::sync::oneshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WorkKind {
    Class,
    Comparison,
}

#[derive(Debug, Clone, Copy)]
enum Phase {
    Running(&'static str),
    Cancelling,
    Committing(&'static str),
}

/// The final transition and a cancel request share a lock. Once a stop is
/// acknowledged, the worker's last scope check must observe cancellation.
#[derive(Debug, Clone)]
pub(super) struct PendingWork {
    phase: Arc<Mutex<Phase>>,
    pub kind: WorkKind,
    token: CancellationToken,
    ctx: Context,
}

impl PendingWork {
    fn new(ctx: &Context, label: &'static str) -> Self {
        Self {
            phase: Arc::new(Mutex::new(Phase::Running(label))),
            token: CancellationToken::new(),
            kind: WorkKind::Comparison,
            ctx: ctx.clone(),
        }
    }

    pub fn jars(
        ctx: &Context,
        store: SessionStore,
        form: SessionLauncherState,
        reply: Option<oneshot::Sender<WindowRpcResponse>>,
    ) -> PendingScreen {
        let task = Self::new(ctx, "Reading base JAR…");
        let worker = task.clone();
        let mut pending = PendingScreen::start(ctx.clone(), task.label(), reply, move || {
            let result = worker.token.with_scope(|scope| {
                ReviewJarsOperation::execute_with_progress(
                    &store,
                    form.jar_request()?,
                    &scope,
                    |stage| {
                        worker.change(match stage {
                            JarStage::Base => Phase::Running("Reading base JAR…"),
                            JarStage::Head => Phase::Running("Reading head JAR…"),
                            JarStage::Entries => {
                                Phase::Running("Comparing archive entries and JVM methods…")
                            }
                            JarStage::Snapshot => Phase::Running("Preparing changed entries…"),
                            JarStage::Publishing => Phase::Committing("Saving JAR review…"),
                        });
                    },
                )
            });
            eyre::ensure!(
                !worker.token.is_cancelled(),
                "JAR comparison cancelled. No review was saved."
            );
            let report = result?;
            worker.change(Phase::Committing("Loading the file list…"));
            Ok(Screen::Review(Box::new(ReviewWindowState::load(
                store,
                report.session_id,
                report.view_id,
            )?)))
        });
        pending.work = Some(task);
        pending
    }

    pub fn java(
        ctx: &Context,
        label: &'static str,
        prepare: impl FnOnce(&CancellationScope) -> eyre::Result<Screen> + Send + 'static,
    ) -> PendingScreen {
        let mut task = Self::new(ctx, label);
        task.kind = WorkKind::Class;
        let worker = task.clone();
        let mut pending = PendingScreen::start(ctx.clone(), label, None, move || {
            let result = worker.token.with_scope(|scope| prepare(&scope));
            worker.change(Phase::Committing("Opening Java diff…"));
            eyre::ensure!(
                !worker.token.is_cancelled(),
                "Java source cancelled. The current view is unchanged."
            );
            result
        });
        pending.work = Some(task);
        pending
    }

    fn status(&self) -> MutexGuard<'_, Phase> {
        self.phase.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, phase: Phase) {
        let mut current = self.status();
        if !matches!(*current, Phase::Cancelling) {
            *current = phase;
        }
        drop(current);
        self.ctx.request_repaint();
    }

    pub fn stop(&self) -> bool {
        let mut phase = self.status();
        if !matches!(*phase, Phase::Running(_)) {
            return false;
        }
        self.token
            .request_cancel("Cancelled from the review window");
        *phase = Phase::Cancelling;
        drop(phase);
        self.ctx.request_repaint();
        true
    }

    pub fn label(&self) -> &'static str {
        match *self.status() {
            Phase::Running(label) | Phase::Committing(label) => label,
            Phase::Cancelling => "Cancelling…",
        }
    }

    pub fn show(&self, ui: &mut Ui) {
        ui.label(self.label());
        let running = matches!(*self.status(), Phase::Running(_));
        if running
            && (ui.button("Cancel   Esc").clicked()
                || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
                || ui.input(|i| i.viewport().close_requested()))
        {
            self.stop();
        }
    }
}

#[test]
fn cancellation_and_publication_are_mutually_exclusive() {
    let ctx = Context::default();
    let task = PendingWork::new(&ctx, "starting");
    let worker = task.clone();
    assert!(task.stop());
    worker.change(Phase::Committing("writing"));
    assert!(worker.token.is_cancelled());
    assert_eq!(task.label(), "Cancelling…");
    assert!(!task.stop());
    let task = PendingWork::new(&ctx, "starting");
    task.change(Phase::Committing("writing"));
    assert!(!task.stop());
    assert!(!task.token.is_cancelled());
}
