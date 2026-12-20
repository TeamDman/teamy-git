use super::DeclarationKind;
use facet::Facet;

/// Coordinates refer to the original UTF-8 bytes. The line and column count
/// from one. The column counts Unicode scalar values, not display cells.
#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct Declaration {
    pub name: String,
    pub kind: DeclarationKind,
    pub container: Option<String>,
    /// Readable Java parameter types for differentiating overloads.
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub parameters: Option<String>,
    /// Enclosing source directives, independent of any target selection.
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub template_branch: Option<String>,
    pub line: usize,
    pub column: usize,
    pub byte_start: usize,
    pub byte_end: usize,
}

impl Declaration {
    #[must_use]
    pub fn signature(&self) -> String {
        let mut label = if self.kind == DeclarationKind::Constructor
            && self.container.as_deref() == Some(&self.name)
        {
            self.name.clone()
        } else {
            self.qualified_name()
        };
        if let Some(types) = &self.parameters {
            label.push_str(types);
        }
        label
    }

    #[must_use]
    pub fn qualified_name(&self) -> String {
        match &self.container {
            Some(container) => format!("{container}.{}", self.name),
            None => self.name.clone(),
        }
    }
}
