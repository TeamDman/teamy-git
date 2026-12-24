use super::Declaration;
use super::DeclarationKind as Kind;
use super::java_parameters;
use arborium::tree_sitter::Node;
use arborium::tree_sitter::Parser;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceLanguage {
    Hcl,
    Java,
    Rust,
    JavaScript,
    TypeScript,
    Toml,
    Json,
    Markdown,
}

impl SourceLanguage {
    #[must_use]
    pub fn for_extension(ext: &str) -> Option<Self> {
        Some(match ext.to_ascii_lowercase().as_str() {
            "hcl" | "tf" | "tfvars" | "tofu" => Self::Hcl,
            "java" => Self::Java,
            "rs" => Self::Rust,
            "toml" => Self::Toml,
            "md" | "markdown" => Self::Markdown,
            "js" | "mjs" | "cjs" | "jsx" => Self::JavaScript,
            "ts" | "mts" | "cts" => Self::TypeScript,
            "json" | "mcmeta" => Self::Json,
            _ => return None,
        })
    }

    #[must_use]
    pub const fn grammar(self) -> &'static str {
        match self {
            Self::Hcl => "hcl",
            Self::Java => "java",
            Self::Rust => "rust",
            Self::JavaScript => "javascript",
            Self::TypeScript => "typescript",
            Self::Toml => "toml",
            Self::Json => "json",
            Self::Markdown => "markdown",
        }
    }

    #[must_use]
    pub const fn has_declarations(self) -> bool {
        matches!(
            self,
            Self::Java | Self::Rust | Self::JavaScript | Self::TypeScript
        )
    }

    /// Extract named declarations in source order, optionally matching a symbol exactly.
    /// A declaration is only an observed candidate, not a resolved type or binding.
    ///
    /// # Errors
    /// Rejects unsupported grammars and files outside Tree-sitter's byte range.
    pub fn declarations(self, text: &str, symbol: Option<&str>) -> eyre::Result<Vec<Declaration>> {
        eyre::ensure!(
            self.has_declarations(),
            "This language does not support declaration lookup"
        );
        let mut occurrences = symbol.map(|needle| {
            // Exclude unambiguous continuations (getValue, target, _get).
            // Let the grammar decide Unicode and language-specific boundaries.
            let adjacent = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
            let bytes = text.as_bytes();
            text.match_indices(needle)
                .filter(move |(start, token)| {
                    !token.is_empty()
                        && !bytes.get(start.wrapping_sub(1)).is_some_and(adjacent)
                        && !bytes.get(start + token.len()).is_some_and(adjacent)
                })
                .peekable()
        });
        if occurrences
            .as_mut()
            .is_some_and(|hits| hits.peek().is_none())
        {
            return Ok(Vec::new());
        }
        let _size = u32::try_from(text.len())?;
        let grammar = arborium::get_language(self.grammar())
            .ok_or_else(|| eyre::eyre!("Missing {} grammar", self.grammar()))?;
        let mut parser = Parser::new();
        parser.set_language(&grammar)?;
        let tree = parser
            .parse(text, None)
            .ok_or_else(|| eyre::eyre!("Could not parse {} source", self.grammar()))?;
        let mut found = Vec::new();
        if let Some(hits) = occurrences {
            // An exact match is always the declaration's explicit name child.
            // Avoid crossing every node in a file just to inspect a few names.
            let root = tree.root_node();
            for (start, token) in hits {
                if let Some(name) = root.named_descendant_for_byte_range(start, start + token.len())
                    && let Some(parent) = name.parent()
                    && let Some(item) = self.declaration(parent, text, symbol)
                    && item.byte_start == start
                {
                    found.push(item);
                }
            }
            return Ok(found);
        }
        let mut cursor = tree.walk();
        // Walk iteratively so deeply nested source cannot exhaust the Rust stack.
        loop {
            let node = cursor.node();
            if let Some(declaration) = self.declaration(node, text, symbol) {
                found.push(declaration);
            }
            if cursor.goto_first_child() {
                continue;
            }
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return Ok(found);
                }
            }
        }
    }

    fn declaration(self, node: Node<'_>, text: &str, symbol: Option<&str>) -> Option<Declaration> {
        let kind = self.classify(node)?;
        let identifier = node.child_by_field_name("name")?;
        if identifier.is_error() || identifier.is_missing() || identifier.named_child_count() != 0 {
            return None;
        }
        let name = text.get(identifier.byte_range())?;
        if name.is_empty() || symbol.is_some_and(|needle| name != needle) {
            return None;
        }
        let start = identifier.start_position();
        let byte_start = identifier.start_byte();
        let line_start = byte_start.checked_sub(start.column)?;
        Some(Declaration {
            name: name.to_owned(),
            kind,
            container: Self::container(node, text),
            parameters: if self == Self::Java
                && matches!(kind, Kind::Method | Kind::Constructor | Kind::Record)
            {
                java_parameters::types(node, text)
            } else {
                None
            },
            template_branch: None,
            line: start.row + 1,
            column: text.get(line_start..byte_start)?.chars().count() + 1,
            byte_start,
            byte_end: identifier.end_byte(),
        })
    }

    fn container(node: Node<'_>, text: &str) -> Option<String> {
        let mut ancestor = node.parent()?;
        loop {
            let field = match ancestor.kind() {
                "impl_item" => Some("type"),
                "class_declaration"
                | "class"
                | "record_declaration"
                | "interface_declaration"
                | "enum_declaration"
                | "annotation_type_declaration"
                | "trait_item"
                | "struct_item"
                | "enum_item"
                | "mod_item" => Some("name"),
                _ => None,
            };
            if let Some(key) = field
                && let Some(owner) = ancestor.child_by_field_name(key)
                && let Some(value) = text.get(owner.byte_range())
            {
                return Some(value.chars().take(120).collect());
            }
            ancestor = ancestor.parent()?;
        }
    }

    fn classify(self, node: Node<'_>) -> Option<Kind> {
        Some(match node.kind() {
            "class_declaration" | "abstract_class_declaration" => Kind::Class,
            "constructor_declaration" | "compact_constructor_declaration" => Kind::Constructor,
            "interface_declaration" | "annotation_type_declaration" => Kind::Interface,
            "record_declaration" => Kind::Record,
            "enum_declaration" | "enum_item" => Kind::Enum,
            "enum_constant" | "enum_variant" => Kind::Variant,
            "struct_item" | "union_item" => Kind::Struct,
            "trait_item" => Kind::Trait,
            "type_item" | "associated_type" | "type_alias_declaration" => Kind::Type,
            "field_declaration" | "public_field_definition" | "property_signature" => Kind::Field,
            "function_declaration" | "generator_function_declaration" | "function_signature" => {
                Kind::Function
            }
            "function_item" | "function_signature_item" => {
                match node.parent().and_then(|p| p.parent()).map(|p| p.kind()) {
                    Some("trait_item" | "impl_item") => Kind::Method,
                    _ => Kind::Function,
                }
            }
            "method_declaration"
            | "method_definition"
            | "method_signature"
            | "abstract_method_signature" => Kind::Method,
            "const_item" | "static_item" => Kind::Constant,
            "mod_item" | "internal_module" => Kind::Module,
            "macro_definition" => Kind::Macro,
            "variable_declarator" if self == Self::Java => match node.parent()?.kind() {
                "field_declaration" => Kind::Field,
                "constant_declaration" => Kind::Constant,
                _ => return None,
            },
            "variable_declarator" => {
                if !matches!(
                    node.parent()?.parent()?.kind(),
                    "program" | "export_statement"
                ) {
                    return None;
                }
                match node.child_by_field_name("value").map(|n| n.kind()) {
                    Some("arrow_function" | "function_expression" | "generator_function") => {
                        Kind::Function
                    }
                    _ => Kind::Variable,
                }
            }
            _ => return None,
        })
    }
}
