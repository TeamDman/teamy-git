//! Local syntax-based declaration lookup. No project files or build scripts are executed.
mod identifier;
mod java_spacing;
pub use identifier::has_name;
pub use identifier::identifier_part;
pub use identifier::symbol_at;
pub use java_spacing::JavaSpacing;
mod declaration;
mod declaration_kind;
mod source_language;
pub use declaration::Declaration;
pub use declaration_kind::DeclarationKind;
pub use source_language::SourceLanguage;
