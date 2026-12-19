#[derive(Clone, Debug, PartialEq, Eq, Copy)]
pub enum DocumentBlockKind {
    Heading {
        level: u8,
    },
    Paragraph,
    ListItem,
    BlockQuote,
    /// Each cell keeps its own source map, including empty cells.
    TableCell {
        columns: usize,
        header: bool,
    },
    CodeBlock,
    PlainLine {
        line_number: usize,
    },
}
