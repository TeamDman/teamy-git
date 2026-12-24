mod java;
mod sfml;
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
use std::panic::resume_unwind;
use std::sync::Arc;
use std::sync::LazyLock;
use std::thread;
use teamy_git_symbols::JavaTemplate;
use teamy_git_symbols::SourceLanguage;
use tracing::Span;

static GRAMMARS: LazyLock<Arc<GrammarStore>> = LazyLock::new(|| Arc::new(GrammarStore::new()));

#[derive(Clone, Copy)]
struct Token {
    start: usize,
    end: usize,
    priority: usize,
    kind: SyntaxKind,
}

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
        let base = base
            .filter(|_| self.lines.iter().any(|l| l.head_line.is_none()))
            .unwrap_or_default();
        let head = head.unwrap_or_default();
        let old_path = old_path.unwrap_or(path);
        let before = || Self::source_tokens(old_path, base);
        let after = || Self::source_tokens(path, head);
        // Keep small/one-sided reviews inline. The two complete sources are
        // independent, so a large diff needs at most one additional worker.
        let (mut old, mut new) = if base.len().min(head.len()) >= 64 * 1024
            && old_path
                .extension()
                .and_then(SourceLanguage::for_extension)
                .is_some()
            && path
                .extension()
                .and_then(SourceLanguage::for_extension)
                .is_some()
            && thread::available_parallelism().is_ok_and(|n| n.get() > 1)
        {
            let span = Span::current();
            thread::scope(|scope| {
                let worker = thread::Builder::new()
                    .name("highlight-base".into())
                    .spawn_scoped(scope, || span.in_scope(before));
                let current = after();
                let previous = match worker {
                    Ok(worker) => worker.join().unwrap_or_else(|panic| resume_unwind(panic)),
                    Err(_) => before(),
                };
                (previous, current)
            })
        } else {
            (before(), after())
        };
        if old.is_empty() && new.is_empty() {
            return;
        }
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

    #[must_use]
    pub fn source_tokens(path: &RepoRelativePath, text: &str) -> Vec<Vec<SyntaxSpan>> {
        if text.is_empty() || u32::try_from(text.len()).is_err() {
            return Vec::new();
        }
        let Some(extension) = path.extension() else {
            return Vec::new();
        };
        if extension.eq_ignore_ascii_case("sfml") || extension.eq_ignore_ascii_case("sfm") {
            return sfml::rows(path, text);
        }
        let Some(language) = SourceLanguage::for_extension(extension) else {
            return Vec::new();
        };
        let mut parser = Highlighter::with_store(Arc::clone(&GRAMMARS));
        if language == SourceLanguage::Java {
            let template = JavaTemplate::scan(path.as_str(), text);
            let mut rows = if let Some(tokens) = java::tokens(text, template.as_ref()) {
                Self::place(text, tokens)
            } else if let Some(plan) = &template
                && let Ok(masked) = plan.highlighting_input()
            {
                Self::tokens(&mut parser, language.grammar(), &masked)
            } else {
                Self::tokens(&mut parser, language.grammar(), text)
            };
            if let Some(plan) = template {
                for (n, raw) in plan.directives() {
                    if let Some(row) = rows.get_mut(n) {
                        *row = Self::directive(raw);
                    }
                }
            }
            return rows;
        }
        Self::tokens(&mut parser, language.grammar(), text)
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
        let Ok(spans) = parser.highlight_spans(language, text) else {
            tracing::warn!(language, "Syntax highlighting unavailable");
            return Vec::new();
        };
        let tokens = spans
            .into_iter()
            .filter_map(|s| {
                Some(Token {
                    start: s.start as usize,
                    end: s.end as usize,
                    priority: s.pattern_index as usize,
                    kind: SyntaxKind::from_capture(&s.capture)?,
                })
            })
            .collect();
        Self::place(text, tokens)
    }

    fn place(text: &str, mut spans: Vec<Token>) -> Vec<Vec<SyntaxSpan>> {
        // Prefer the last query for equal ranges. An earlier, enclosing
        // capture keeps its color when it covers a nested capture.
        spans.sort_unstable_by_key(|s| (s.start, Reverse(s.end), Reverse(s.priority)));
        let index = SourceLineIndex::new(text);
        let mut lines: Vec<Vec<SyntaxSpan>> = vec![vec![]; index.line_count()];
        let mut used = 0;
        for span in spans {
            let kind = span.kind;
            let start = span.start.max(used);
            let end = span.end;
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

    #[test]
    fn alternate_headers_share_a_body_without_losing_method_and_record_names() {
        let path = RepoRelativePath::parse("core-liquid-template/Widget.java").unwrap();
        let input = concat!(
            "{% if screen %}\n",
            "class Widget extends Screen {\n",
            "{% else %}\n",
            "class Widget implements AutoCloseable {\n",
            "{% endif %}\n",
            "    int selected;\n",
            "    static final int MAX_SIZE = 5;\n",
            "    {% if original %}\n",
            "    public void draw(int x) {\n",
            "    {% else %}\n",
            "    public void draw(float x) {\n",
            "    {% endif %}\n",
            "        call(x);\n",
            "    }\n",
            "    record Size(int x) { Size { check(x); } }\n",
            "}\n"
        );
        let mut doc = SourceDiff::head_only(input);
        doc.highlight(&path, None, Some(input));
        let count = |name: &str, kind| {
            doc.lines
                .iter()
                .map(|line| {
                    line.syntax
                        .iter()
                        .filter(|span| {
                            span.kind == kind && span.bytes.slice_utf8(&line.text).unwrap() == name
                        })
                        .count()
                })
                .sum::<usize>()
        };
        assert_eq!(count("Widget", SyntaxKind::Type), 2);
        assert_eq!(count("draw", SyntaxKind::Function), 2);
        assert_eq!(count("call", SyntaxKind::Function), 1);
        assert_eq!(count("Size", SyntaxKind::Type), 2);
        assert_eq!(count("selected", SyntaxKind::Field), 1);
        assert_eq!(count("MAX_SIZE", SyntaxKind::Number), 1);
    }

    #[test]
    fn a_comment_in_one_arm_cannot_color_the_other() {
        let input = concat!(
            "{% if flag %}\n",
            "/* comment begins\n",
            "{% else %}\n",
            "class Other {}\n",
            "/* also a comment\n",
            "{% endif %}\n",
            "end */\n",
            "record Shared(int value) {}"
        );
        let mut doc = SourceDiff::head_only(input);
        let path = RepoRelativePath::parse("core-liquid-template/Demo.java").unwrap();
        doc.highlight(&path, None, Some(input));
        let has = |i: usize, kind| doc.lines[i].syntax.iter().any(|s| s.kind == kind);
        assert!(has(1, SyntaxKind::Comment));
        assert!(has(2, SyntaxKind::Template));
        assert!(!has(3, SyntaxKind::Comment));
        assert!(has(3, SyntaxKind::Type));
        assert!(has(4, SyntaxKind::Comment));
        assert!(has(6, SyntaxKind::Comment));
        assert!(has(7, SyntaxKind::Type));
    }

    #[test]
    fn large_pins_match_their_independent_syntax() {
        use crate::domain::BaseDeletionIndicator;
        use crate::domain::LineRange;
        let path = RepoRelativePath::parse("src/Example.java").unwrap();
        let pad = " ".repeat(64 * 1024);
        let before = format!("/* old{pad}\npublic class Gone {{}}\n*/");
        let after = format!("// new{pad}\npublic class Now {{}}");
        let mut diff = SourceDiff::from_hunks(
            &before,
            &after,
            &[LineRange::new(1, 2).unwrap()],
            &[BaseDeletionIndicator {
                base_lines: LineRange::new(1, 3).unwrap(),
                head_anchor_line: 1,
                deleted_line_count: 3,
            }],
            true,
        );
        diff.highlight(&path, Some(&before), Some(&after));
        let a = SourceDiff::source_tokens(&path, &before);
        let b = SourceDiff::source_tokens(&path, &after);
        assert_eq!(diff.lines.len(), 5);
        for line in diff.lines {
            let expected = match line.head_line {
                Some(n) => &b[n - 1],
                None => &a[line.base_line.unwrap() - 1],
            };
            assert_eq!(&line.syntax, expected);
        }
    }

    #[test]
    fn terraform_and_hcl_files_highlight_blocks_attributes_strings_functions_and_comments() {
        let input = concat!(
            "# Azure storage account\n",
            "resource \"azurerm_storage_account\" \"main\" {\n",
            "  name                     = lower(var.account_name)\n",
            "  min_tls_version          = \"TLS1_2\"\n",
            "  https_traffic_only       = true\n",
            "  retention_days           = 30\n",
            "}\n"
        );
        for file in [
            "infra/main.tf",
            "infra/dev.tfvars",
            "infra/module.hcl",
            "infra/stack.tofu",
        ] {
            let path = RepoRelativePath::parse(file).unwrap();
            let rows = SourceDiff::source_tokens(&path, input);
            assert_eq!(rows.len(), 7, "{file}");
            let has = |row: usize, kind: SyntaxKind, needle: &str| {
                let line = input.lines().nth(row).unwrap();
                rows[row]
                    .iter()
                    .any(|span| span.kind == kind && span.bytes.slice_utf8(line).unwrap() == needle)
            };
            assert!(
                has(0, SyntaxKind::Comment, "# Azure storage account"),
                "{file}"
            );
            assert!(has(1, SyntaxKind::Keyword, "resource"), "{file}");
            assert!(
                has(1, SyntaxKind::Literal, "\"azurerm_storage_account\""),
                "{file}"
            );
            assert!(has(2, SyntaxKind::Field, "name"), "{file}");
            assert!(has(2, SyntaxKind::Function, "lower"), "{file}");
            assert!(has(2, SyntaxKind::Field, "account_name"), "{file}");
            assert!(has(3, SyntaxKind::Literal, "\"TLS1_2\""), "{file}");
            assert!(has(4, SyntaxKind::Number, "true"), "{file}");
            assert!(has(5, SyntaxKind::Number, "30"), "{file}");
        }
    }
}
