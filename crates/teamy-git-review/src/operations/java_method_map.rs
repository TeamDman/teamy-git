//! Cross-check exact Vineflower identities against parsed Java declaration
//! boundaries. Never guess an overload by matching a name in source text.
use crate::document::SourceLineIndex;
use crate::domain::LineRange;
use crate::domain::MethodKey;
use arborium::tree_sitter::Node;
use arborium::tree_sitter::Parser;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use teamy_git_vineflower::JavaFile;
use teamy_git_vineflower::MethodToken;

#[derive(Debug)]
pub(super) struct JavaMethodMap {
    pub text: String,
    pub syntax_errors: bool,
    lines: SourceLineIndex,
    ranges: BTreeMap<MethodKey, LineRange>,
}

impl JavaMethodMap {
    pub fn new(source: JavaFile) -> Self {
        let lines = SourceLineIndex::new(&source.text);
        let mut syntax_errors = true;
        let ranges = map(&source, &lines, &mut syntax_errors).unwrap_or_default();
        Self {
            text: source.text,
            syntax_errors,
            lines,
            ranges,
        }
    }

    pub fn method(&self, key: &MethodKey) -> Option<LineRange> {
        self.ranges.get(key).copied()
    }

    pub fn slice(&self, range: LineRange) -> Option<&str> {
        let start = self.lines.line_byte_range(range.start_line)?.start;
        let end = self.lines.line_byte_range(range.end_line)?.end;
        self.text.get(start..end)
    }
}

fn map(
    file: &JavaFile,
    lines: &SourceLineIndex,
    syntax_errors: &mut bool,
) -> Option<BTreeMap<MethodKey, LineRange>> {
    let mut parser = Parser::new();
    parser.set_language(&arborium::get_language("java")?).ok()?;
    let tree = parser.parse(&file.text, None)?;
    let root = tree.root_node();
    *syntax_errors = root.has_error();
    let positions = Utf16Offsets::new(&file.text);
    let mut keys = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut ranges = BTreeMap::new();
    for token in &file.methods {
        let key = MethodKey {
            name: token.name.clone(),
            descriptor: token.descriptor.clone(),
        };
        // Ambiguous metadata invalidates focusing. The whole class remains readable.
        if !keys.insert(key.clone()) || !names.insert((token.line, token.column)) {
            return None;
        }
        if let Some(range) = declaration(&file.text, lines, &positions, root, token) {
            ranges.insert(key, range);
        }
    }
    Some(ranges)
}

fn declaration(
    text: &str,
    lines: &SourceLineIndex,
    positions: &Utf16Offsets,
    root: Node<'_>,
    token: &MethodToken,
) -> Option<LineRange> {
    let start = positions.byte(token.line, token.column)?;
    let end = positions.byte(token.line, token.end_column)?;
    if start >= end {
        return None;
    }
    let name = root.named_descendant_for_byte_range(start, end)?;
    let node = name.parent()?;
    // The import block may contain a compiler-generated name such as Foo.1.
    // Require a valid declaration even if a different part of the file failed.
    if node.has_error()
        || name.byte_range() != (start..end)
        || node.child_by_field_name("name")? != name
    {
        return None;
    }
    match node.kind() {
        "method_declaration" if text.get(start..end)? == token.name => {}
        "constructor_declaration" | "compact_constructor_declaration" if token.name == "<init>" => {
        }
        _ => return None,
    }
    let range = LineRange::new(node.start_position().row + 1, node.end_position().row + 1).ok()?;
    let prefix = text.get(lines.line_byte_range(range.start_line)?.start..node.start_byte())?;
    let suffix = text.get(node.end_byte()..lines.line_byte_range(range.end_line)?.end)?;
    (prefix.trim().is_empty() && suffix.trim().is_empty()).then_some(range)
}

// Vineflower counts Java char values. The Rust grammar reports UTF-8 bytes.
// Build the conversion once per bounded class, including exact line ends.
struct Utf16Offsets {
    starts: Vec<usize>,
    offsets: Vec<usize>,
}

impl Utf16Offsets {
    fn new(text: &str) -> Self {
        let mut starts = vec![0];
        let mut offsets = Vec::with_capacity(text.len() + 1);
        for (byte, c) in text.char_indices() {
            offsets.push(byte);
            if c.len_utf16() == 2 {
                offsets.push(usize::MAX);
            }
            if c == '\n' {
                starts.push(offsets.len());
            }
        }
        offsets.push(text.len());
        Self { starts, offsets }
    }

    fn byte(&self, line: usize, column: usize) -> Option<usize> {
        let start = *self.starts.get(line.checked_sub(1)?)?;
        let position = start.checked_add(column.checked_sub(1)?)?;
        if self.starts.get(line).is_some_and(|end| position >= *end) {
            return None;
        }
        self.offsets
            .get(position)
            .copied()
            .filter(|p| *p != usize::MAX)
    }
}

#[cfg(test)]
mod tests;
