use facet::Facet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Facet)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum DeclarationKind {
    Class,
    Constructor,
    Interface,
    Record,
    Enum,
    Variant,
    Struct,
    Trait,
    Type,
    Field,
    Function,
    Method,
    Constant,
    Module,
    Macro,
    Variable,
}

impl DeclarationKind {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Class => "class",
            Self::Constructor => "constructor",
            Self::Interface => "interface",
            Self::Record => "record",
            Self::Enum => "enum",
            Self::Variant => "variant",
            Self::Struct => "struct",
            Self::Trait => "trait",
            Self::Type => "type",
            Self::Field => "field",
            Self::Function => "function",
            Self::Method => "method",
            Self::Constant => "constant",
            Self::Module => "module",
            Self::Macro => "macro",
            Self::Variable => "variable",
        }
    }
}
