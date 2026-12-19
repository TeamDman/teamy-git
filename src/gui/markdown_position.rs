/// Scroll history and one-shot targets belong to the rendered page, separate
/// from the old/new sides of a source diff.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct MarkdownPosition {
    pub heading: Option<usize>,
    pub offset: f32,
    pub restore: bool,
    pub reveal: bool,
}

impl MarkdownPosition {
    pub fn jump(heading: Option<usize>) -> Self {
        Self {
            heading,
            reveal: heading.is_some(),
            restore: heading.is_none(),
            offset: 0.,
        }
    }
}
