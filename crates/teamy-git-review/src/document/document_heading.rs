use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct DocumentHeading {
    pub number: usize,
    pub line: usize,
    pub block: usize,
    pub level: u8,
    pub text: String,
    pub fragment: String,
}
