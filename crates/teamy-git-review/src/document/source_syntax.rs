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
use teamy_git_symbols::JavaTemplate;
use teamy_git_symbols::SourceLanguage;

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
        self.highlight_paths(path, None, base, head);
    }

    pub(crate) fn highlight_paths(
        &mut self,
        path: &RepoRelativePath,
        old_path: Option<&RepoRelativePath>,
        base: Option<&str>,
        head: Option<&str>,
    ) {
        let mut parser = Highlighter::with_store(Arc::clone(&GRAMMARS));
        let mut old = if self.lines.iter().any(|l| l.head_line.is_none()) {
            Self::source_tokens(
                &mut parser,
                old_path.unwrap_or(path),
                base.unwrap_or_default(),
            )
        } else {
            Vec::new()
        };
        let mut new = Self::source_tokens(&mut parser, path, head.unwrap_or_default());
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

    fn source_tokens(
        parser: &mut Highlighter,
        path: &RepoRelativePath,
        text: &str,
    ) -> Vec<Vec<SyntaxSpan>> {
        let Some(language) = path.extension().and_then(SourceLanguage::for_extension) else {
            return Vec::new();
        };
        if language == SourceLanguage::Java
            && let Some(plan) = JavaTemplate::scan(path.as_str(), text)
            && let Ok(masked) = plan.highlighting_input()
        {
            let mut rows = Self::tokens(parser, language.grammar(), &masked);
            for (n, raw) in plan.directives() {
                // A Java capture may cross a blanked line. Replace its color
                // with spans calculated from the original UTF-8 directive.
                if let Some(row) = rows.get_mut(n) {
                    *row = Self::directive(raw);
                }
            }
            return rows;
        }
        Self::tokens(parser, language.grammar(), text)
    }

    fn directive(raw: &str) -> Vec<SyntaxSpan> {
        let tag = raw.trim_start_matches('\u{feff}').trim();
        let end = raw.trim_end().len();
        let start = end - tag.len();
        // The scanner has already checked both delimiters and the keyword.
        let body = tag[2..tag.len() - 2].trim();
        let arg = body
            .split_once(char::is_whitespace)
            .map_or("", |(_, expr)| expr.trim());
        let span = |start, end, kind| SyntaxSpan {
            bytes: ByteRange { start, end },
            kind,
        };
        if arg.is_empty() {
            return vec![span(start, end, SyntaxKind::Template)];
        }
        let arg_end = start + tag[..tag.len() - 2].trim_end().len();
        let arg_start = arg_end - arg.len();
        vec![
            span(start, arg_start, SyntaxKind::Template),
            span(arg_start, arg_end, SyntaxKind::TemplateArgument),
            span(arg_end, end, SyntaxKind::Template),
        ]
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

    #[test]
    fn template_colors_use_original_byte_ranges_and_do_not_leak_across_lines() {
        let path = RepoRelativePath::parse("core-liquid-template/src/Demo.java").unwrap();
        let input = concat!(
            "\u{feff}  {% if features.é  %}\r\n",
            "public class Old {}\r\n",
            "   {% else %}   \n",
            "public class Next {}\n",
            "{% endif %}\n",
            "{% case version %}\n",
            "{% when \"💬\", \"v1\" %}\n",
            "class Other {}\n",
            "{% endcase %}"
        );
        let mut diff = SourceDiff::head_only(input);
        let before = diff.clone();
        diff.highlight(&path, None, Some(input));
        let rows = &diff.lines;
        assert_eq!(rows.len(), 9);
        for (old, new) in before.lines.iter().zip(rows) {
            assert_eq!(new.text, old.text);
            assert_eq!(new.head_bytes, old.head_bytes);
            assert_eq!(new.ending, old.ending);
            let mut cursor = 0;
            for span in &new.syntax {
                assert!(span.bytes.start >= cursor);
                assert!(span.bytes.end > span.bytes.start);
                span.bytes.slice_utf8(&new.text).unwrap();
                cursor = span.bytes.end;
            }
        }
        let text = |row: usize, i: usize| {
            let span = rows[row].syntax[i];
            (span.kind, span.bytes.slice_utf8(&rows[row].text).unwrap())
        };
        assert_eq!(text(0, 0), (SyntaxKind::Template, "{% if "));
        assert_eq!(text(0, 1), (SyntaxKind::TemplateArgument, "features.é"));
        assert_eq!(text(0, 2), (SyntaxKind::Template, "  %}"));
        assert_eq!(text(2, 0), (SyntaxKind::Template, "{% else %}"));
        assert_eq!(text(6, 1), (SyntaxKind::TemplateArgument, "\"💬\", \"v1\""));
        assert_eq!(text(8, 0), (SyntaxKind::Template, "{% endcase %}"));
        for i in [1, 3, 7] {
            assert!(
                rows[i]
                    .syntax
                    .iter()
                    .any(|span| span.kind == SyntaxKind::Type)
            );
        }
    }

    #[test]
    fn old_path_controls_template_detection_and_ordinary_java_keeps_its_literals() {
        use crate::domain::DiffSide;
        let old = RepoRelativePath::parse("core-liquid-template/A.java").unwrap();
        let new = RepoRelativePath::parse("src/A.java").unwrap();
        let raw =
            "class A { String example = \"\"\"\n{% if x %}\n{% else %}\n{% endif %}\n\"\"\"; }";
        let mut standard = SourceDiff::head_only(raw);
        standard.highlight(&new, None, Some(raw));
        assert!(
            standard
                .lines
                .iter()
                .flat_map(|row| &row.syntax)
                .all(|s| !matches!(s.kind, SyntaxKind::Template | SyntaxKind::TemplateArgument))
        );
        let mut moved = SourceDiff::one_side(raw, DiffSide::Base);
        moved.highlight_paths(&new, Some(&old), Some(raw), None);
        assert_eq!(moved.lines[2].syntax[0].kind, SyntaxKind::Template);
    }
}
