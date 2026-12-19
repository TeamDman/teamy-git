use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use std::time::SystemTime;
use tokio::fs;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::sleep;
#[derive(Debug)]
pub struct StoreChangeWatcher(JoinHandle<()>);
impl StoreChangeWatcher {
    async fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
        let meta = fs::metadata(path).await.ok()?;
        Some((meta.modified().ok()?, meta.len()))
    }
    #[must_use]
    pub fn start(
        session: PathBuf,
        view: PathBuf,
        tx: mpsc::Sender<()>,
        wake_ui: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self(tokio::spawn(async move {
            let read = || async { (Self::stamp(&session).await, Self::stamp(&view).await) };
            let mut previous = read().await;
            loop {
                sleep(Duration::from_millis(400)).await;
                let current = read().await;
                if current != previous {
                    previous = current;
                    if tx.send(()).await.is_err() {
                        break;
                    }
                    wake_ui();
                }
            }
        }))
    }
}
impl Drop for StoreChangeWatcher {
    fn drop(&mut self) {
        self.0.abort();
    }
}
