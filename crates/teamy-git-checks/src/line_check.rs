use super::ReviewTopic;

/// Offset in either the added or removed lines of one change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineCheck {
    pub topic: ReviewTopic,
    pub on_head: bool,
    pub offset: usize,
}
