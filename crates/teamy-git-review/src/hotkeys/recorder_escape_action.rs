/// Outcome of pressing Escape while a [`KeySequenceRecorder`](super::KeySequenceRecorder) is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecorderEscapeAction {
    /// Cleared recorded strokes or error and resumed listening.
    Cleared,
    /// Recorder was already empty; caller should cancel/close recording.
    Cancelled,
}
