/// A rendered document may open a link or reveal the original lines
/// behind a deletion marker. Text selection is handled independently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MarkdownClick {
    Resize(u8),
    Link(usize),
    Deletion(usize),
}
