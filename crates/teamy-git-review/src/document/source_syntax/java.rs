//! Feed the Java grammar only the byte ranges belonging to each alternative.
//! Tree-sitter still reports original positions, including skipped lines.
use super::Token;
use crate::domain::SyntaxKind;
use arborium::lang_java;
use arborium::tree_sitter::Parser;
use arborium::tree_sitter::Point;
use arborium::tree_sitter::Query;
use arborium::tree_sitter::QueryCursor;
use arborium::tree_sitter::Range;
use arborium::tree_sitter::StreamingIterator;
use std::sync::LazyLock;
use teamy_git_symbols::JavaTemplate;
use tracing::Span;

// More specific built-in captures (such as uppercase constants) outrank
// the field rule. Include Java records and their compact constructors.
static QUERY: LazyLock<Option<Query>> = LazyLock::new(|| {
    let query = format!(
        "(field_declaration declarator: (variable_declarator name: (identifier) @property))\n{}\n\
         (record_declaration name: (identifier) @type)\n\
         (compact_constructor_declaration name: (identifier) @type)",
        lang_java::HIGHLIGHTS_QUERY
    );
    Query::new(&lang_java::language().into(), &query)
        .map_err(|err| {
            tracing::warn!(%err,"Could not extend Java highlighting");
        })
        .ok()
});

// Bound the additional work from repeated shared source. On overflow use the
// one-pass projection, retaining directive colors and all review coordinates.
const MAX_PROJECTED: usize = 4 * 1024 * 1024;
const MAX_CAPTURES: usize = 512 * 1024;

#[tracing::instrument(
    name = "highlight_java",
    level = "info",
    skip_all,
    fields(passes, bytes, spans)
)]
pub(super) fn tokens(text: &str, template: Option<&JavaTemplate<'_>>) -> Option<Vec<Token>> {
    let query = QUERY.as_ref()?;
    let mut parser = Parser::new();
    parser.set_language(&lang_java::language().into()).ok()?;
    let mut cursor = QueryCursor::new();
    let mut tokens = Vec::new();
    let mut passes = 0;
    let mut bytes = 0;
    if let Some(plan) = template {
        let mut lines = vec![0];
        lines.extend(text.match_indices('\n').map(|(at, _)| at + 1));
        let point = |byte| {
            let row = lines.partition_point(|&at| at <= byte) - 1;
            Point {
                row,
                column: byte - lines[row],
            }
        };
        for ranges in plan.branches() {
            let included: Vec<_> = ranges
                .map(|part| Range {
                    start_byte: part.start,
                    end_byte: part.end,
                    start_point: point(part.start),
                    end_point: point(part.end),
                })
                .collect();
            if included.is_empty() {
                continue;
            }
            bytes += included
                .iter()
                .map(|r| r.end_byte - r.start_byte)
                .sum::<usize>();
            if bytes > MAX_PROJECTED {
                return None;
            }
            passes += 1;
            parser.set_included_ranges(&included).ok()?;
            collect(
                query,
                &mut parser,
                &mut cursor,
                text,
                &included,
                &mut tokens,
            )?;
        }
    } else {
        passes = 1;
        bytes = text.len();
        collect(query, &mut parser, &mut cursor, text, &[], &mut tokens)?;
    }
    Span::current()
        .record("passes", passes)
        .record("bytes", bytes)
        .record("spans", tokens.len());
    Some(tokens)
}

fn collect(
    query: &Query,
    parser: &mut Parser,
    cursor: &mut QueryCursor,
    text: &str,
    included: &[Range],
    tokens: &mut Vec<Token>,
) -> Option<()> {
    let tree = parser.parse(text, None)?;
    let mut matches = cursor.matches(query, tree.root_node(), text.as_bytes());
    while let Some(matched) = matches.next() {
        for capture in matched.captures {
            let Some(kind) =
                SyntaxKind::from_capture(query.capture_names()[capture.index as usize])
            else {
                continue;
            };
            let start = capture.node.start_byte();
            let end = capture.node.end_byte();
            let token = Token {
                start,
                end,
                kind,
                priority: matched.pattern_index,
            };
            if included.is_empty() {
                tokens.push(token);
                continue;
            }
            // Even inside a multiline literal, never color a branch skipped
            // by this pass. The other pass will supply its own tokens.
            let first = included.partition_point(|r| r.end_byte <= start);
            for part in included[first..].iter().take_while(|r| r.start_byte < end) {
                if tokens.len() >= MAX_CAPTURES {
                    return None;
                }
                tokens.push(Token {
                    start: start.max(part.start_byte),
                    end: end.min(part.end_byte),
                    ..token
                });
            }
        }
    }
    Some(())
}
