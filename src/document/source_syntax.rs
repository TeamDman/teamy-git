use super::SourceDiff;
use super::SourceLineIndex;
use crate::domain::ByteRange;
use crate::domain::RepoRelativePath;
use crate::domain::SyntaxKind;
use crate::domain::SyntaxSpan;
use arborium::GrammarStore;
use arborium::Highlighter;
use std::cmp::Reverse;
use std::mem;
use std::sync::Arc;
use std::sync::LazyLock;

static GRAMMARS: LazyLock<Arc<GrammarStore>> = LazyLock::new(|| Arc::new(GrammarStore::new()));

impl SourceDiff {
    /// Parse each side as a complete source file so that deletions cannot
    /// change the syntax state of the following head lines (or vice versa).
    pub(crate) fn highlight(
        &mut self,
        path: &RepoRelativePath,
        base: Option<&str>,
        head: Option<&str>,
    ) {
        let Some(ext) = path.extension() else { return };
        let language = ext.to_ascii_lowercase();
        let language = match language.as_str() {
            "java" => "java",
            "rs" => "rust",
            "toml" => "toml",
            "md" | "markdown" => "markdown",
            "js" | "mjs" | "cjs" | "jsx" => "javascript",
            "ts" | "mts" | "cts" => "typescript",
            "json" | "mcmeta" => "json",
            _ => return,
        };
        let mut parser = Highlighter::with_store(Arc::clone(&GRAMMARS));
        let mut old = if self.lines.iter().any(|l| l.head_line.is_none()) {
            Self::tokens(&mut parser, language, base.unwrap_or_default())
        } else {
            Vec::new()
        };
        let mut new = Self::tokens(&mut parser, language, head.unwrap_or_default());
        for line in &mut self.lines {
            let tokens = match (line.head_line, line.base_line) {
                (Some(n), _) => new.get_mut(n - 1),
                (None, Some(n)) => old.get_mut(n - 1),
                (None, None) => None,
            };
            if let Some(tokens) = tokens {
                line.syntax = mem::take(tokens);
            }
        }
    }

    fn tokens(parser: &mut Highlighter, language: &str, text: &str) -> Vec<Vec<SyntaxSpan>> {
        // The native grammar's offsets are u32. If there is no matching
        // grammar or parse result the reader still shows the original bytes.
        if text.is_empty() || u32::try_from(text.len()).is_err() {
            return Vec::new();
        }
        let Ok(mut spans) = parser.highlight_spans(language, text) else {
            tracing::warn!(language, "Syntax highlighting unavailable");
            return Vec::new();
        };
        // Prefer the last query for equal ranges. An earlier, enclosing
        // capture keeps its color when it covers a nested capture.
        spans.sort_unstable_by_key(|s| (s.start, Reverse(s.end), Reverse(s.pattern_index)));
        let index = SourceLineIndex::new(text);
        let mut lines: Vec<Vec<SyntaxSpan>> = vec![vec![]; index.line_count()];
        let mut used = 0;
        for span in spans {
            let Some(kind) = SyntaxKind::from_capture(&span.capture) else {
                continue;
            };
            let start = (span.start as usize).max(used);
            let end = span.end as usize;
            if start >= end || text.get(start..end).is_none() {
                continue;
            }
            used = end;
            for n in index.line_for_byte(start)..=index.line_for_byte(end - 1) {
                let Some(row) = index.line_byte_range(n) else {
                    continue;
                };
                let raw = &text[row.start..row.end];
                let body = raw
                    .strip_suffix("\r\n")
                    .or_else(|| raw.strip_suffix('\n'))
                    .unwrap_or(raw);
                let bytes = ByteRange {
                    start: start.saturating_sub(row.start),
                    end: (end - row.start).min(body.len()),
                };
                if !bytes.is_empty() {
                    lines[n - 1].push(SyntaxSpan { bytes, kind });
                }
            }
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiline_tokens_respect_crlf_unicode_and_empty_lines() {
        let mut parser = Highlighter::new();
        let input = "/* 🦀\r\n\r\n   end */ public class Hello {}\n";
        let rows = SourceDiff::tokens(&mut parser, "java", input);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0][0].bytes.slice_utf8("/* 🦀").unwrap(), "/* 🦀");
        assert_eq!(rows[0][0].kind, SyntaxKind::Comment);
        assert_eq!(rows[1], []);
        assert_eq!(rows[2][0].kind, SyntaxKind::Comment);
        assert!(rows[2].iter().any(|s| s.kind == SyntaxKind::Keyword));
        for (line, spans) in input.lines().zip(rows) {
            let mut cursor = 0;
            for span in spans {
                assert!(span.bytes.start >= cursor);
                span.bytes.slice_utf8(line).unwrap();
                cursor = span.bytes.end;
            }
        }
    }
}
