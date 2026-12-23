use arborium::tree_sitter::Node;
use arborium::tree_sitter::Parser;

/// Conservative syntax-based formatting classification, not a semantic proof.
/// Preserve literal, comment, attribute and macro text. Unknown syntax stays in review.
pub(crate) fn equivalent(before: &str, after: &str) -> bool {
    if before == after || before.len().max(after.len()) > 1024 * 1024 {
        return false;
    }
    let classify = || {
        let mut parser = Parser::new();
        parser.set_language(&arborium::get_language("rust")?).ok()?;
        let left = parser.parse(before, None)?;
        let right = parser.parse(after, None)?;
        if left.root_node().has_error() || right.root_node().has_error() {
            return None;
        }
        let a = signature(left.root_node(), before)?;
        let b = signature(right.root_node(), after)?;
        Some(a == b)
    };
    classify().unwrap_or(false)
}

fn signature(root: Node<'_>, source: &str) -> Option<Vec<String>> {
    let mut result = Vec::new();
    let mut budget = 150_000;
    visit(root, source, 0, &mut budget, &mut result)?;
    Some(result)
}

fn visit(
    node: Node<'_>,
    source: &str,
    depth: usize,
    budget: &mut usize,
    out: &mut Vec<String>,
) -> Option<()> {
    if depth > 128 || *budget == 0 || node.is_missing() || node.is_error() {
        return None;
    }
    *budget -= 1;
    let text = source.get(node.byte_range())?;
    let kind = node.kind();
    if kind == "use_declaration"
        && !node.prev_named_sibling().is_some_and(|prev| {
            matches!(
                prev.kind(),
                "attribute_item" | "inner_attribute_item" | "line_comment" | "block_comment"
            )
        })
        && let Some(paths) = simple_imports(text)
    {
        for path in paths {
            out.push(format!("use:{path}"));
        }
        return Some(());
    }
    out.push(format!("start:{kind}"));
    if node.child_count() == 0
        || kind.contains("literal")
        || kind.contains("comment")
        || kind.contains("attribute")
        || kind.contains("macro")
        || kind.contains("token_tree")
    {
        out.push(format!("text:{text}"));
    } else {
        let mut cursor = node.walk();
        let mut end = node.start_byte();
        for (i, child) in node.children(&mut cursor).enumerate() {
            if !source
                .get(end..child.start_byte())?
                .bytes()
                .all(|b| b.is_ascii_whitespace())
            {
                return None;
            }
            end = child.end_byte();
            // These grammars allow a final comma without changing arity.
            // Never strip a tuple, pattern, or macro token-tree comma.
            let trailing = child.kind() == ","
                && matches!(
                    kind,
                    "type_arguments" | "type_parameters" | "arguments" | "parameters"
                )
                && child
                    .next_sibling()
                    .is_some_and(|next| matches!(next.kind(), ">" | ")"))
                && i + 2 == node.child_count();
            if !trailing {
                visit(child, source, depth + 1, budget, out)?;
            }
        }
        if !source
            .get(end..node.end_byte())?
            .bytes()
            .all(|b| b.is_ascii_whitespace())
        {
            return None;
        }
    }
    out.push(format!("end:{kind}"));
    Some(())
}

fn is_simple_identifier(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && s != "self"
}

fn is_qualified_import(s: &str) -> bool {
    s.split("::").all(is_simple_identifier)
}

/// Only straightforward, unadorned imports in unchanged order are normalized.
/// Aliases, globs, nested groups, comments, self imports, and public imports stay exact.
fn simple_imports(text: &str) -> Option<Vec<String>> {
    let path = text.strip_prefix("use")?.trim().strip_suffix(';')?;
    // An alias has whitespace between words. Never concatenate those words.
    if path
        .split_ascii_whitespace()
        .collect::<Vec<_>>()
        .windows(2)
        .any(|parts| {
            parts[0]
                .as_bytes()
                .last()
                .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
                && parts[1]
                    .as_bytes()
                    .first()
                    .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
        })
    {
        return None;
    }
    let compact: String = path.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    if let Some((prefix, group)) = compact.split_once("::{") {
        if !is_qualified_import(prefix) {
            return None;
        }
        let members = group.strip_suffix('}')?;
        let members = members.strip_suffix(',').unwrap_or(members);
        if members.is_empty() {
            return None;
        }
        members
            .split(',')
            .map(|member| is_simple_identifier(member).then(|| format!("{prefix}::{member}")))
            .collect()
    } else {
        is_qualified_import(&compact).then_some(vec![compact])
    }
}

#[cfg(test)]
mod tests {
    use super::equivalent;

    #[test]
    fn formatting_and_simple_import_splits() {
        assert!(equivalent(
            "use crate::{A, B};\nuse eyre::{Result, ensure, eyre};\nfn f(){call::<T<'static>>(a,b);}",
            "use crate::A;\nuse crate::B;\nuse eyre::Result;\nuse eyre::ensure;\nuse eyre::eyre;\nfn f() {\n call::<\n T<'static>,\n >(a, b,);\n}",
        ));
        assert!(equivalent(
            "fn f(){let _x = 1 + 2;}",
            "fn f() { let _x=1+2; }"
        ));
    }

    #[test]
    fn retain_meaningful_or_unknown_changes() {
        for (before, after) in [
            ("fn f(){let _x=(1);}", "fn f(){let _x=(1,);}"),
            ("fn f(){let _x=\"a b\";}", "fn f(){let _x=\"ab\";}"),
            ("fn f(){/* a */}", "fn f(){/* b */}"),
            ("fn f(){m!(a,b);}", "fn f(){m!(a,b,);}"),
            (
                "macro_rules! m{(a)=>{1};(a,)=>{2}} fn f(){m!(a);}",
                "macro_rules! m{(a)=>{1};(a,)=>{2}} fn f(){m!(a,);}",
            ),
            ("use foo as bar;", "use fooasbar;"),
            (
                "#[cfg(test)] use crate::{A,B};",
                "#[cfg(test)] use crate::A; use crate::B;",
            ),
            ("use crate::{A,B};", "use crate::B; use crate::A;"),
            ("fn f(){call::<T>(a);}", "fn f(){call::<U>(a);}"),
            ("fn f(){let _x = a;}", "fn f(){let _x = { a };}"),
            ("fn f(){let _x = ;}", "fn f(){let _x = ; }"),
        ] {
            assert!(!equivalent(before, after), "{before} -> {after}");
        }
    }
}
