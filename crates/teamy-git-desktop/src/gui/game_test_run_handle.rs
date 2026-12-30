use super::game_test_executor::GameTestExecutor;
use super::game_test_run_event::GameTestRunEvent;
use eframe::egui::Context;
use std::sync::Arc;
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::Instant;
use teamy_cancellation::CancellationToken;
use teamy_git_review::test_run::GameTestKeepOpen;
use teamy_git_review::test_run::GameTestRunnerMode;
use teamy_git_review::test_run::TestDiscovery;

/// Active non-blocking `GameTest` execution owned by the modal; cancelling or dropping kills the runner.
#[derive(Debug)]
pub(super) struct GameTestRunHandle {
    pub(super) mode: GameTestRunnerMode,
    pub(super) filter: String,
    pub(super) started_at: Instant,
    pub(super) cancel_requested: bool,
    cancel: CancellationToken,
    pub(super) event_rx: Receiver<GameTestRunEvent>,
}

impl GameTestRunHandle {
    pub(super) fn start(
        ctx: Context,
        executor: Arc<dyn GameTestExecutor>,
        discovery: TestDiscovery,
        filter: String,
        mode: GameTestRunnerMode,
        keep_open: Option<GameTestKeepOpen>,
    ) -> eyre::Result<Self> {
        let cancel = CancellationToken::new();
        let worker_cancel = cancel.clone();
        let (tx, event_rx) = mpsc::channel();
        let run_filter = filter.clone();
        thread::Builder::new()
            .name("teamy-git-gametest-run".into())
            .spawn(move || {
                let result = worker_cancel
                    .with_scope(|scope| {
                        let stream_tx = tx.clone();
                        let stream_ctx = ctx.clone();
                        executor.run(
                            &discovery,
                            &run_filter,
                            mode,
                            keep_open,
                            &scope,
                            &mut |line| {
                                let _ = stream_tx.send(GameTestRunEvent::Output(line));
                                stream_ctx.request_repaint();
                            },
                        )
                    })
                    .map_err(|error| format!("{error:#}"));
                let _ = tx.send(GameTestRunEvent::Finished(Box::new(result)));
                ctx.request_repaint();
            })?;
        Ok(Self {
            mode,
            filter,
            started_at: Instant::now(),
            cancel_requested: false,
            cancel,
            event_rx,
        })
    }

    pub(super) fn request_cancel(&mut self, reason: &'static str) {
        self.cancel_requested = true;
        self.cancel.request_cancel(reason);
    }
}

impl Drop for GameTestRunHandle {
    fn drop(&mut self) {
        self.cancel.request_cancel("GameTests dialog closed");
    }
}
