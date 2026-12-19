/// Scroll history and one-shot targets belong to the rendered page, separate
/// from the old/new sides of a source diff.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct MarkdownPosition {
    pub heading: Option<usize>,
    /// Source byte to reveal within a block when navigating in both panes.
    pub source: Option<usize>,
    pub offset: f32,
    pub restore: bool,
    pub reveal: bool,
}

impl MarkdownPosition {
    pub fn follow_source(&mut self, byte: Option<usize>) {
        self.source = byte;
        self.heading = None;
        self.restore = false;
        self.reveal = byte.is_some();
    }

    pub fn jump(heading: Option<usize>) -> Self {
        Self {
            heading,
            source: None,
            reveal: heading.is_some(),
            restore: heading.is_none(),
            offset: 0.,
        }
    }
}
