use eframe::egui::Context;
use teamy_cancellation::CancellationToken;
use teamy_git_review::operations::ReposActivityOperation;
use teamy_git_review::operations::ReposActivityReport;
use teamy_git_review::operations::ReposActivityRequest;
use tokio::sync::oneshot;
use tokio::task;

/// Non-blocking background handle for one cancellable Repos Activity scan.
#[derive(Debug)]
pub(super) struct ReposActivityJob {
    cancel: CancellationToken,
    result: oneshot::Receiver<eyre::Result<ReposActivityReport>>,
}

impl ReposActivityJob {
    pub(super) fn start(ctx: Context, request: ReposActivityRequest) -> Self {
        let cancel = CancellationToken::new();
        let worker_cancel = cancel.clone();
        let (tx, result) = oneshot::channel();
        tokio::spawn(async move {
            let loaded = task::spawn_blocking(move || {
                worker_cancel.with_scope(|scope| ReposActivityOperation::execute(&request, &scope))
            })
            .await
            .map_err(eyre::Report::from)
            .and_then(|inner| inner);
            if tx.send(loaded).is_ok() {
                ctx.request_repaint();
            }
        });
        Self { cancel, result }
    }

    pub(super) fn cancel(&self, reason: &'static str) {
        self.cancel.request_cancel(reason);
    }

    pub(super) fn try_finish(&mut self) -> Option<eyre::Result<ReposActivityReport>> {
        match self.result.try_recv() {
            Ok(outcome) => Some(outcome),
            Err(oneshot::error::TryRecvError::Empty) => None,
            Err(error) => Some(Err(error.into())),
        }
    }
}
