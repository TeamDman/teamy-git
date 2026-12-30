use super::ChordDispatchOutcome;
use super::DEFAULT_CHORD_TIMEOUT;
use super::KeySequence;
use super::KeyStroke;
use super::PendingChord;
use std::time::Duration;
use std::time::Instant;

/// App-agnostic pending-chord state machine for VS Code-style two-stroke shortcuts.
#[derive(Clone, Debug)]
pub struct ChordDispatcher {
    pending: Option<PendingChord>,
    timeout: Duration,
    last_mismatch: Option<(KeyStroke, KeyStroke, Instant)>,
}

impl Default for ChordDispatcher {
    fn default() -> Self {
        Self::new(DEFAULT_CHORD_TIMEOUT)
    }
}

impl ChordDispatcher {
    #[must_use]
    pub const fn new(timeout: Duration) -> Self {
        Self {
            pending: None,
            timeout,
            last_mismatch: None,
        }
    }

    #[must_use]
    pub const fn timeout(&self) -> Duration {
        self.timeout
    }

    #[must_use]
    pub const fn pending(&self) -> Option<PendingChord> {
        self.pending
    }

    #[must_use]
    pub const fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Cancel an active pending chord (for example on Escape, focus loss, or pointer click).
    /// Returns `true` if a pending chord was active.
    pub fn cancel(&mut self) -> bool {
        self.last_mismatch = None;
        self.pending.take().is_some()
    }

    /// Expire a stale pending chord or transient mismatch notice.
    /// Returns `true` if a pending chord timed out.
    pub fn expire_if_needed(&mut self, now: Instant) -> bool {
        if let Some((_, _, shown_at)) = self.last_mismatch
            && now.saturating_duration_since(shown_at) >= self.timeout
        {
            self.last_mismatch = None;
        }
        if let Some(pending) = self.pending
            && now.saturating_duration_since(pending.started_at) >= self.timeout
        {
            self.pending = None;
            return true;
        }
        false
    }

    /// Remaining time before the pending chord or mismatch notice expires.
    #[must_use]
    pub fn remaining_timeout(&self, now: Instant) -> Option<Duration> {
        if let Some(pending) = self.pending {
            return Some(
                self.timeout
                    .saturating_sub(now.saturating_duration_since(pending.started_at)),
            );
        }
        if let Some((_, _, shown_at)) = self.last_mismatch {
            return Some(
                self.timeout
                    .saturating_sub(now.saturating_duration_since(shown_at)),
            );
        }
        None
    }

    /// Status/footer text while waiting for a chord's second stroke or reporting a mismatch.
    #[must_use]
    pub fn status_message(&self, now: Instant) -> Option<String> {
        if let Some(pending) = self.pending
            && now.saturating_duration_since(pending.started_at) < self.timeout
        {
            return Some(format!(
                "Waiting for second key of chord ({} …)",
                pending.prefix
            ));
        }
        if let Some((prefix, second, shown_at)) = self.last_mismatch
            && now.saturating_duration_since(shown_at) < self.timeout
        {
            return Some(format!("({prefix} {second}) is not bound"));
        }
        None
    }

    /// Feed one logical keystroke into the dispatcher.
    pub fn feed<A>(
        &mut self,
        stroke: KeyStroke,
        now: Instant,
        resolve_exact: impl Fn(KeySequence) -> Option<A>,
        has_prefix: impl Fn(KeyStroke) -> bool,
    ) -> ChordDispatchOutcome<A> {
        self.expire_if_needed(now);
        self.last_mismatch = None;
        if let Some(pending) = self.pending.take() {
            let sequence = KeySequence::chord(pending.prefix, stroke);
            if let Some(action) = resolve_exact(sequence) {
                return ChordDispatchOutcome::Matched(action);
            }
            self.last_mismatch = Some((pending.prefix, stroke, now));
            return ChordDispatchOutcome::CancelledMismatch {
                prefix: pending.prefix,
                second: stroke,
            };
        }
        if let Some(action) = resolve_exact(KeySequence::single(stroke)) {
            return ChordDispatchOutcome::Matched(action);
        }
        if has_prefix(stroke) {
            self.pending = Some(PendingChord {
                prefix: stroke,
                started_at: now,
            });
            return ChordDispatchOutcome::Pending(stroke);
        }
        ChordDispatchOutcome::Unmatched
    }
}
