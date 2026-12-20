use super::ComparePicker;
use super::CompareResults;
use super::PendingScreen;
use super::Screen;
use super::SessionLauncherState;
use super::theme;
use crate::domain::CompareFilter;
use crate::domain::LauncherMode;
use crate::operations::ReviewBatchOperation;
use crate::operations::ReviewBatchRequest;
use crate::store::SessionStore;
use crate::window_ipc::BatchProgress;
use crate::window_ipc::WindowRpcResponse;
use eframe::egui::Align;
use eframe::egui::Context;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::Ui;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::MutexGuard;
use std::sync::PoisonError;
use teamy_cancellation::CancellationToken;
use tokio::sync::oneshot;

#[derive(Clone, Debug)]
pub(super) struct BatchTask {
    progress: Arc<Mutex<BatchProgress>>,
    cancel: CancellationToken,
}

impl BatchTask {
    pub fn start(
        ctx: &Context,
        store: SessionStore,
        mut form: SessionLauncherState,
        reply: Option<oneshot::Sender<WindowRpcResponse>>,
    ) -> PendingScreen {
        let jars = form.mode == LauncherMode::Jars;
        let (base, head, label) = if jars {
            (&form.base_jar, &form.head_jar, "Comparing JAR builds…")
        } else {
            (
                &form.base_folder,
                &form.head_folder,
                "Comparing folder pairs…",
            )
        };
        let request = ReviewBatchRequest {
            base: base.trim().into(),
            head: head.trim().into(),
            pairs: form.selected_pairs().to_vec(),
            // This form represents the user's last visible selection. Do
            // not silently add a new version created since the picker ran.
            all_sources: false,
        };
        let task = Self::new(&request.pairs);
        let worker = task.clone();
        let repaint = ctx.clone();
        let mut pending = PendingScreen::start(ctx.clone(), label, reply, move || {
            let batch = worker.cancel.with_scope(|scope| {
                let progress = |done, _, key: Option<&str>| {
                    worker.advance(done, key);
                    repaint.request_repaint();
                };
                if jars {
                    ReviewBatchOperation::execute_jars(&store, &request, false, &scope, progress)
                } else {
                    ReviewBatchOperation::execute_with_tags(
                        &store,
                        &request,
                        form.selected_tags()?,
                        &scope,
                        progress,
                    )
                }
            });
            if worker.cancel.is_cancelled() {
                eyre::bail!("Batch cancelled. No reviews were saved.");
            }
            let report = batch?;
            let results = CompareResults::load(
                &store,
                &report.session_ids(),
                CompareFilter::default(),
                None,
                None,
                false,
            )?;
            form.refresh(&store);
            Ok(Screen::Batch(
                Box::new(form),
                Box::new(ComparePicker::Results(results)),
            ))
        });
        pending.batch = Some(task);
        pending
    }

    fn new(pairs: &[String]) -> Self {
        Self {
            progress: Arc::new(Mutex::new(BatchProgress {
                completed: 0,
                total: pairs.len(),
                current_pair: pairs.first().cloned(),
                cancelling: false,
            })),
            cancel: CancellationToken::new(),
        }
    }

    fn status(&self) -> MutexGuard<'_, BatchProgress> {
        self.progress.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn snapshot(&self) -> BatchProgress {
        self.status().clone()
    }

    fn advance(&self, completed: usize, next: Option<&str>) {
        let mut progress = self.status();
        if !progress.cancelling {
            progress.completed = completed;
            progress.current_pair = next.map(str::to_owned);
        }
    }

    /// Serialize cancellation with the last checkpoint so that a success
    /// reply to Cancel means the worker cannot start publishing reviews.
    pub fn stop(&self) -> bool {
        let mut progress = self.status();
        if !progress.can_cancel() {
            return false;
        }
        self.cancel.request_cancel("Batch cancelled");
        progress.cancelling = true;
        true
    }

    pub fn show(&self, ui: &mut Ui) {
        let progress = self.snapshot();
        if progress.cancelling {
            ui.label("Cancelling batch…");
        } else if let Some(pair) = progress.current_pair {
            ui.label(theme::title(
                format!("Scanning {} of {}", progress.completed + 1, progress.total),
                15.,
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Cancel   Esc").clicked()
                    || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
                    || ui.input(|i| i.viewport().close_requested())
                {
                    self.stop();
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(theme::secondary(&pair)).truncate())
                        .on_hover_text(pair);
                });
            });
        } else {
            ui.label("Saving reviews and comparing changes…");
        }
    }
}

#[test]
fn a_stop_and_the_start_of_publication_are_mutually_exclusive() {
    let pairs = ["a".to_owned(), "b".to_owned()];
    let task = BatchTask::new(&pairs);
    task.advance(1, Some("b"));
    assert!(task.stop());
    task.advance(2, None);
    assert_eq!(task.snapshot().completed, 1);
    assert!(task.cancel.is_cancelled());
    assert!(!task.stop());
    let task = BatchTask::new(&pairs);
    task.advance(2, None);
    assert!(!task.stop());
    assert!(!task.cancel.is_cancelled());
}
