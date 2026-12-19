#[derive(Clone, Debug, PartialEq, Eq, Copy)]
pub enum DocumentBlockKind {
    Heading { level: u8 },
    Paragraph,
    ListItem,
    BlockQuote,
    CodeBlock,
    PlainLine { line_number: usize },
}
