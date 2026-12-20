use super::BatchTask;
use super::PendingWork;
use super::Screen;
use crate::window_ipc::WindowRpcResponse;
use eframe::egui::Context;
use tokio::sync::oneshot;
use tokio::task;

#[derive(Debug)]
pub(super) struct PendingScreen {
    pub modal: bool,
    pub label: &'static str,
    pub batch: Option<BatchTask>,
    pub work: Option<PendingWork>,
    pub result: oneshot::Receiver<eyre::Result<Screen>>,
    pub reply: Option<oneshot::Sender<WindowRpcResponse>>,
}

impl PendingScreen {
    pub fn start(
        ctx: Context,
        label: &'static str,
        reply: Option<oneshot::Sender<WindowRpcResponse>>,
        load: impl FnOnce() -> eyre::Result<Screen> + Send + 'static,
    ) -> Self {
        Self::start_async(ctx, label, reply, async move {
            task::spawn_blocking(load).await?
        })
    }

    pub fn start_async(
        ctx: Context,
        label: &'static str,
        reply: Option<oneshot::Sender<WindowRpcResponse>>,
        load: impl Future<Output = eyre::Result<Screen>> + Send + 'static,
    ) -> Self {
        let (tx, result) = oneshot::channel();
        tokio::spawn(async move {
            let loaded = load.await;
            if tx.send(loaded).is_ok() {
                ctx.request_repaint();
            }
        });
        Self {
            label,
            modal: false,
            batch: None,
            work: None,
            result,
            reply,
        }
    }
}
