use super::KeyStroke;

/// Result of feeding one [`KeyStroke`] into a [`ChordDispatcher`](super::ChordDispatcher).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChordDispatchOutcome<A> {
    /// Matched a single-stroke binding or completed a pending two-stroke chord.
    Matched(A),
    /// Entered pending-chord mode; caller should consume the stroke and surface status.
    Pending(KeyStroke),
    /// A pending chord was active, and this stroke did not complete any bound chord.
    /// The pending state is cleared and the stroke should be consumed.
    CancelledMismatch {
        prefix: KeyStroke,
        second: KeyStroke,
    },
    /// No pending chord was active and this stroke matched neither a binding nor a prefix.
    Unmatched,
}
