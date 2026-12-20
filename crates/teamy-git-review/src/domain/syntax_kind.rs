use facet::Facet;

#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum SyntaxKind {
    Comment,
    Keyword,
    Type,
    Function,
    Attribute,
    Literal,
    Number,
    Field,
    Heading,
    /// Delimiters and control word of a standalone Java template directive.
    Template,
    /// The expression or value following that word. Never evaluated.
    TemplateArgument,
}

impl SyntaxKind {
    pub(crate) fn from_capture(capture: &str) -> Option<Self> {
        let prefix = capture.split('.').next()?;
        match prefix {
            "comment" => Some(Self::Comment),
            "keyword" | "include" | "repeat" | "conditional" | "exception" | "storageclass"
            | "qualifier" | "module" => Some(Self::Keyword),
            "type" | "constructor" | "namespace" => Some(Self::Type),
            "function" | "method" => Some(Self::Function),
            "attribute" | "annotation" | "tag" => Some(Self::Attribute),
            "string" | "character" | "escape" => Some(Self::Literal),
            "number" | "float" | "boolean" | "constant" => Some(Self::Number),
            "field" | "property" | "label" => Some(Self::Field),
            "title" | "heading" => Some(Self::Heading),
            _ if capture.starts_with("markup.heading") => Some(Self::Heading),
            _ if capture.starts_with("variable.builtin") => Some(Self::Keyword),
            _ => None,
        }
    }
}
