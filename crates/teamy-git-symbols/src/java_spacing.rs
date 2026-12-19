use arborium::tree_sitter::Node;
use arborium::tree_sitter::Parser;
use arborium::tree_sitter::TreeCursor;
use facet::Facet;

/// Matching Java syntax and tokens with changes limited to physical CRLF
/// versus LF and spacing between tokens. This describes the source only. Changed
/// line numbers can still affect stack traces and debug metadata.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Facet)]
pub struct JavaSpacing {
    pub tokens: usize,
    pub changed_gaps: usize,
    /// Number of multiline tokens differing only in physical CRLF versus LF.
    pub multiline_endings: usize,
}

impl JavaSpacing {
    const MAX_BYTES: usize = 1024 * 1024;
    const MAX_NODES: usize = 250_000;

    /// Compare complete Java bodies. A parser error, missing node, Unicode
    /// escape, unfamiliar gap or exceeded bound leaves the file for review.
    #[must_use]
    pub fn compare(before: &str, after: &str) -> Option<Self> {
        if before == after || !eligible(before) || !eligible(after) {
            return None;
        }
        // Cheap rejection for edits to any non-whitespace byte. This test
        // alone cannot distinguish a changed string, token join or operator.
        if !before
            .bytes()
            .filter(|&byte| non_space(byte))
            .eq(after.bytes().filter(|&byte| non_space(byte)))
        {
            return None;
        }
        let mut parser = Parser::new();
        parser.set_language(&arborium::get_language("java")?).ok()?;
        let left = parser.parse(before, None)?;
        if left.root_node().has_error() {
            return None;
        }
        let right = parser.parse(after, None)?;
        if right.root_node().has_error() {
            return None;
        }
        let mut a = left.walk();
        let mut b = right.walk();
        let mut old = 0;
        let mut new = 0;
        let mut result = Self::default();
        // Walk the two trees in lockstep without recursion, including
        // anonymous punctuation, comments and field names.
        for _ in 0..Self::MAX_NODES {
            let x = a.node();
            let y = b.node();
            if x.kind_id() != y.kind_id()
                || x.child_count() != y.child_count()
                || a.field_id() != b.field_id()
                || x.is_missing()
                || y.is_missing()
                || x.is_extra() != y.is_extra()
                || x.is_named() != y.is_named()
            {
                return None;
            }
            if x.child_count() > 0
                && !matches!(
                    x.kind(),
                    "string_literal" | "character_literal" | "template_expression"
                )
            {
                if !(a.goto_first_child() && b.goto_first_child()) {
                    return None;
                }
                continue;
            }
            let (g1, t1) = take(before, x, &mut old)?;
            let (g2, t2) = take(after, y, &mut new)?;
            if t1.is_empty() {
                return None;
            }
            if t1 != t2 {
                if !multiline_endings_only(x.kind(), t1, t2) {
                    return None;
                }
                result.multiline_endings += 1;
            }
            result.tokens += 1;
            result.changed_gaps += usize::from(g1 != g2);
            if !advance(&mut a, &mut b)? {
                let tail1 = gap(before.get(old..)?)?;
                let tail2 = gap(after.get(new..)?)?;
                result.changed_gaps += usize::from(tail1 != tail2);
                return (result.changed_gaps > 0).then_some(result);
            }
        }
        None
    }
}

// A block comment or a text block can contain physical line endings
// inside one grammar token. Compare only CRLF versus LF there. Eligible
// input has no lone CR. Keep every indentation byte and escaped character.
fn multiline_endings_only(kind: &str, before: &str, after: &str) -> bool {
    let multiline = kind == "block_comment"
        || (kind == "string_literal"
            && before.starts_with("\"\"\"")
            && after.starts_with("\"\"\""));
    multiline
        && before
            .bytes()
            .filter(|&byte| byte != b'\r')
            .eq(after.bytes().filter(|&byte| byte != b'\r'))
}

fn non_space(byte: u8) -> bool {
    !matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | 0x0c)
}

fn eligible(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= JavaSpacing::MAX_BYTES
        && !text.contains("\\u")
        && !text.contains('\0')
        && text
            .match_indices('\r')
            .all(|(i, _)| text.as_bytes().get(i + 1) == Some(&b'\n'))
}

fn gap(part: &str) -> Option<&str> {
    (!part.bytes().any(non_space)).then_some(part)
}

fn take<'s>(text: &'s str, node: Node<'_>, cursor: &mut usize) -> Option<(&'s str, &'s str)> {
    let start = node.start_byte();
    let mut end = node.end_byte();
    let leading = gap(text.get(*cursor..start)?)?;
    // Some grammar versions include the CR of a CRLF in a line comment.
    if node.kind() == "line_comment"
        && text.get(start..end)?.ends_with('\r')
        && text.as_bytes().get(end) == Some(&b'\n')
    {
        end -= 1;
    }
    *cursor = end;
    Some((leading, text.get(start..end)?))
}

fn advance(left: &mut TreeCursor<'_>, right: &mut TreeCursor<'_>) -> Option<bool> {
    loop {
        let next = left.goto_next_sibling();
        if right.goto_next_sibling() != next {
            return None;
        }
        if next {
            return Some(true);
        }
        let parent = left.goto_parent();
        if right.goto_parent() != parent {
            return None;
        }
        if !parent {
            return Some(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accept_only_byte_differences_between_matching_java_tokens() {
        let a = "class A {\r\n // Keep this\r\n String name = \"test\";\r\n\r\n}\r\n";
        let b = "\tclass A{\n// Keep this\nString name=\"test\";\n}";
        let evidence = JavaSpacing::compare(a, b).unwrap();
        assert_eq!(evidence.tokens, 10);
        assert!(evidence.changed_gaps >= 5);
        assert_eq!(JavaSpacing::compare(b, a), Some(evidence));
        assert_eq!(JavaSpacing::compare(a, a), None);
        assert!(JavaSpacing::compare("class X {int a;}", "class X {\x0cint a; }").is_some());
    }

    #[test]
    fn align_physical_crlf_only_within_multiline_comments_and_text_blocks() {
        let a = "class A {\r\n /* line 1\r\n  line 2 */ String s = \"\"\"\r\n   a\\r\r\n   b\r\n   \"\"\";\r\n}";
        let b = a.replace("\r\n", "\n").replace("class A {", "class A{");
        let delta = JavaSpacing::compare(a, &b).unwrap();
        assert_eq!(delta.multiline_endings, 2);
        assert_eq!(JavaSpacing::compare(&b, a), Some(delta));
        for changed in [
            b.replace("   b", "  b"),
            b.replace("   \"\"\"", "  \"\"\""),
            b.replace("line 1", "line  1"),
            b.replace("  line 2", " line 2"),
            b.replace("a\\r", "a"),
            b.replace("a\\r", "a \\r"),
            b.replace("a\\r", "a\r"),
            b.replace("line 1", "line 1\n"),
        ] {
            assert_eq!(JavaSpacing::compare(a, &changed), None);
        }
    }

    #[test]
    fn preserve_literals_comments_token_boundaries_and_unparsed_bytes() {
        for (before, after) in [
            ("String s=\"a b\";", "String s=\"ab\";"),
            (
                "String s=\"\"\"\n a\n\"\"\";",
                "String s=\"\"\"\n  a\n\"\"\";",
            ),
            ("/* one two */", "/* one  two */"),
            ("// one  two\n", "// one two\n"),
            ("int arg;", "intarg;"),
            ("int x = a + ++b;", "int x = a++ + b;"),
            ("int x = a + +b;", "int x = a++b;"),
            ("int a;", "int b;"),
            ("int a;", "int a;\r"),
            ("String s=\"\\u000a\";", "String s = \"\\u000a\";"),
            ("int a;", "int\u{a0}a;"),
            ("int a;", "int\0 a;"),
            ("void f() {", "void f(){"),
        ] {
            let left = format!("class Example {{ {before} }}");
            let right = format!("class Example {{ {after} }}");
            assert_eq!(
                JavaSpacing::compare(&left, &right),
                None,
                "{before:?} and {after:?}"
            );
            assert_eq!(JavaSpacing::compare(&right, &left), None);
        }
        let excessive = " ".repeat(JavaSpacing::MAX_BYTES);
        assert_eq!(
            JavaSpacing::compare("class A{}", &format!("{excessive}class A{{}}")),
            None
        );
    }
}
