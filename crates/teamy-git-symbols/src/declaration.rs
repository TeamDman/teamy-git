use super::DeclarationKind;
use facet::Facet;

/// Coordinates refer to the original UTF-8 bytes. The line and column count
/// from one. The column counts Unicode scalar values, not display cells.
#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct Declaration {
    pub name: String,
    pub kind: DeclarationKind,
    pub container: Option<String>,
    pub line: usize,
    pub column: usize,
    pub byte_start: usize,
    pub byte_end: usize,
}

impl Declaration {
    #[must_use]
    pub fn qualified_name(&self) -> String {
        match &self.container {
            Some(container) => format!("{container}.{}", self.name),
            None => self.name.clone(),
        }
    }
}
