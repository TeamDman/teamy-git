//! Short type lists for Java overload selection. Do not include parameter
//! names, default expressions, documentation or annotations in the label.
use arborium::tree_sitter::Node;

pub(super) fn types(node: Node<'_>, source: &str) -> Option<String> {
    let params = node.child_by_field_name("parameters")?;
    if params.has_error() || params.byte_range().len() > 8192 {
        return None;
    }
    let mut types = Vec::new();
    let mut cursor = params.walk();
    for param in params.named_children(&mut cursor) {
        let ty = match param.kind() {
            "formal_parameter" => param.child_by_field_name("type")?,
            "spread_parameter" => {
                let mut children = param.walk();
                param
                    .named_children(&mut children)
                    .find(|n| !matches!(n.kind(), "modifiers" | "line_comment" | "block_comment"))?
            }
            "receiver_parameter" | "line_comment" | "block_comment" => continue,
            _ => return None,
        };
        let raw = source.get(ty.byte_range())?;
        if raw.contains(['@', '/', '\0', '"', '\'']) {
            return None;
        }
        let mut label = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if param.kind() == "spread_parameter" {
            label.push_str("...");
        } else if let Some(dims) = param.child_by_field_name("dimensions") {
            let raw = source.get(dims.byte_range())?;
            if !raw
                .chars()
                .all(|c| c.is_whitespace() || matches!(c, '[' | ']'))
            {
                return None;
            }
            label.extend(raw.chars().filter(|c| !c.is_whitespace()));
        }
        types.push(label);
    }
    let mut result = format!("({})", types.join(", "));
    if result.len() > 240 {
        result.truncate(result.floor_char_boundary(236));
        result.push_str("…)");
    }
    Some(result)
}
