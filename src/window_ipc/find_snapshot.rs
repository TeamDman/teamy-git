use facet::Facet;

/// Metadata about matches. The search text and matched contents stay private.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FindSnapshot {
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub match_count: usize,
    pub selected_number: Option<usize>,
    pub truncated: bool,
    /// One-based displayed block in Markdown, including individual table cells.
    pub block: Option<usize>,
    /// One-based column within the source row or displayed Markdown block.
    pub column: Option<usize>,
}
