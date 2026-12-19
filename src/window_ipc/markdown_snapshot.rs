use super::LinkPickerSnapshot;
use facet::Facet;

/// Heading and link labels, queries and raw destinations stay in the document.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct MarkdownSnapshot {
    pub heading_count: usize,
    pub link_count: usize,
    pub links_truncated: bool,
    pub heading: Option<usize>,
    pub picker: Option<LinkPickerSnapshot>,
}
