//! Interactive waits use the same time reference for the UI and the worker.
//! Re-sample wall time to recover after laptop sleep where the monotonic clock
//! may have paused. A backwards wall-clock jump never extends the delay.
use super::StarTime;
use eyre::eyre;
use std::time::Duration;
use std::time::Instant;
use std::time::SystemTime;
use teamy_cancellation::CancellationScope;
use tokio::time::sleep;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotaWait {
    pub delay: Duration,
    pub resume_until: Option<StarTime>,
    pub pages: u32,
    pub requests: u32,
    pub remaining: Option<u64>,
    started: Instant,
    wall_start: SystemTime,
}

impl QuotaWait {
    #[must_use]
    pub fn new(
        delay: Duration,
        resume_until: Option<StarTime>,
        pages: u32,
        requests: u32,
        remaining: Option<u64>,
    ) -> Self {
        Self {
            delay,
            resume_until,
            pages,
            requests,
            remaining,
            started: Instant::now(),
            wall_start: SystemTime::now(),
        }
    }

    #[must_use]
    pub fn time_left(&self) -> Duration {
        let elapsed = self
            .started
            .elapsed()
            .max(self.wall_start.elapsed().unwrap_or_default());
        self.delay.saturating_sub(elapsed)
    }

    pub(super) async fn wait(self, cancel: &CancellationScope) -> eyre::Result<()> {
        loop {
            let left = self.time_left();
            if left.is_zero() {
                return Ok(());
            }
            tokio::select! {
                biased;
                () = cancel.cancelled() => return Err(eyre!("Star refresh cancelled while waiting for GitHub quota")),
                () = sleep(left.min(Duration::from_secs(5))) => {}
            }
        }
    }
}
