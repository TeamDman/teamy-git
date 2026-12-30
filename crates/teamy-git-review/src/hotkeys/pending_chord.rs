use super::KeyStroke;
use std::time::Duration;
use std::time::Instant;

/// Default window for entering the second stroke of a chord.
pub const DEFAULT_CHORD_TIMEOUT: Duration = Duration::from_millis(1800);

/// An active chord prefix waiting for its completing stroke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingChord {
    pub prefix: KeyStroke,
    pub started_at: Instant,
}
