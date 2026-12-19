use super::ReviewWindowState;
use crate::window_ipc::WindowRpcResponse;
use eframe::egui::Context;
use tokio::sync::oneshot;
use tokio::task;

#[derive(Debug)]
pub(super) struct PendingReview {
    pub result: oneshot::Receiver<eyre::Result<ReviewWindowState>>,
    pub reply: Option<oneshot::Sender<WindowRpcResponse>>,
}

impl PendingReview {
    pub fn start(
        ctx: Context,
        reply: Option<oneshot::Sender<WindowRpcResponse>>,
        load: impl FnOnce() -> eyre::Result<ReviewWindowState> + Send + 'static,
    ) -> Self {
        let (tx, result) = oneshot::channel();
        tokio::spawn(async move {
            let loaded = task::spawn_blocking(load)
                .await
                .unwrap_or_else(|e| Err(e.into()));
            if tx.send(loaded).is_ok() {
                ctx.request_repaint();
            }
        });
        Self { result, reply }
    }
}
