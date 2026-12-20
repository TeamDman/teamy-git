//! Small lexical highlighter for Super Factory Manager programs. The same
//! words can be labels, item names or instructions, depending on context.
//! Never run a program or infer diagnostics from a target-specific grammar.
use super::SourceDiff;
use crate::domain::ByteRange;
use crate::domain::RepoRelativePath;
use crate::domain::SyntaxKind as Kind;
use crate::domain::SyntaxSpan;
use teamy_git_symbols::JavaTemplate;

// Punctuation-heavy inputs can otherwise produce one layout section per byte.
// Leave the over-budget line and the rest of that side as unstyled source.
const MAX_LINE_SPANS: usize = 4096;
const MAX_SIDE_SPANS: usize = 128 * 1024;

#[derive(Default)]
struct Scanner {
    quoted: bool,
    resources: bool,
}

pub(super) fn rows(path: &RepoRelativePath, source: &str) -> Vec<Vec<SyntaxSpan>> {
    let mut scanner = Scanner::default();
    let mut remaining = MAX_SIDE_SPANS;
    // The same projection directives occur in the Java and program templates.
    let plan = JavaTemplate::scan(path.as_str(), source);
    let mut tags = plan.iter().flat_map(JavaTemplate::directives).peekable();
    source
        .lines()
        .enumerate()
        .map_while(|(row, line)| {
            let spans = if tags.next_if(|(index, _)| *index == row).is_some() && !scanner.quoted {
                SourceDiff::directive(line)
            } else {
                scanner.scan(line)?
            };
            remaining = remaining.checked_sub(spans.len())?;
            Some(spans)
        })
        .collect()
}

impl Scanner {
    fn scan(&mut self, line: &str) -> Option<Vec<SyntaxSpan>> {
        let mut spans = Vec::new();
        let mut start = 0;
        while start < line.len() {
            let remaining = &line[start..];
            let first = remaining.as_bytes()[0];
            let (width, kind) = if self.quoted || first == b'"' {
                let skip = usize::from(!self.quoted);
                let end = closing_quote(&remaining[skip..]);
                self.quoted = end.is_none();
                (
                    end.map_or(remaining.len(), |n| skip + n),
                    Some(Kind::Literal),
                )
            } else if remaining.starts_with("--") {
                (remaining.len(), Some(Kind::Comment))
            } else if matches!(first, b'<' | b'>' | b'=') {
                let equal = first != b'=' && remaining.as_bytes().get(1) == Some(&b'=');
                (1 + usize::from(equal), Some(Kind::Type))
            } else if first == b'+' {
                (1, Some(Kind::Keyword))
            } else {
                let width = remaining.len() - remaining.trim_start_matches(word_char).len();
                if width == 0 {
                    start += remaining.chars().next().map_or(1, char::len_utf8);
                    continue;
                }
                (width, self.word(&remaining[..width]))
            };
            let end = start + width;
            if let Some(kind) = kind {
                if spans.len() == MAX_LINE_SPANS {
                    return None;
                }
                spans.push(SyntaxSpan {
                    bytes: ByteRange { start, end },
                    kind,
                });
            }
            start = end;
        }
        Some(spans)
    }

    fn word(&mut self, word: &str) -> Option<Kind> {
        if word.starts_with('#') {
            return Some(Kind::Attribute);
        }
        if word.contains([':', '*', '/']) {
            return Some(Kind::Field);
        }
        let number = word.strip_suffix(['G', 'g']).unwrap_or(word);
        if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) {
            return Some(Kind::Number);
        }
        // Avoid allocating an uppercase copy of an unbounded identifier.
        let mut buf = [0; 16];
        let key = if word.len() <= buf.len() && word.is_ascii() {
            let bytes = &mut buf[..word.len()];
            bytes.copy_from_slice(word.as_bytes());
            bytes.make_ascii_uppercase();
            str::from_utf8(bytes).ok()?
        } else {
            ""
        };
        Some(match key {
            "INPUT" | "OUTPUT" | "HAS" | "EXCEPT" | "RETAIN" | "TAG" => {
                self.resources = true;
                Kind::Keyword
            }
            "FROM" | "TO" | "IF" | "EVERY" | "DO" | "END" | "ELSE" | "THEN" => {
                self.resources = false;
                Kind::Keyword
            }
            "TRUE" | "FALSE" => Kind::Number,
            "TICK" | "TICKS" | "SECOND" | "SECONDS" => Kind::Field,
            "NAME" | "FORGET" | "ROUND" | "ROBIN" | "LABEL" | "BLOCK" | "EQ" | "GT" | "LT"
            | "LE" | "GE" | "STRING" | "GUID" | "OBJECT" => Kind::Type,
            "REDSTONE" if self.resources => Kind::Field,
            "OVERALL" | "SOME" | "ONE" | "LONE" | "NOT" | "AND" | "OR" | "WHERE" | "SLOT"
            | "SLOTS" | "EACH" | "EMPTY" | "IN" | "WITH" | "WITHOUT" | "BY" | "TOP" | "BOTTOM"
            | "NORTH" | "EAST" | "SOUTH" | "WEST" | "SIDE" | "LEFT" | "RIGHT" | "FRONT"
            | "BACK" | "NULL" | "GLOBAL" | "G" | "PLUS" | "OFFSET" | "FRAME" | "FOR" | "MOD"
            | "RENDER" | "IMAGE" | "REDSTONE" | "PULSE" | "LET" | "BE" | "PLAYER" | "OF"
            | "LIKE" | "FIELD" | "INVOKE" | "CAPABILITY" | "AS" | "CREATE" | "BROADCAST"
            | "CHANNEL" | "NEW" | "CLIENT" | "SERVER" | "BTW" | "JSON" | "MOVE" | "SELF"
            | "WORLD" | "PROGRAM" => Kind::Keyword,
            _ if self.resources => Kind::Field,
            _ => return None,
        })
    }
}

fn word_char(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '*' | '#' | ':' | '/' | '.')
}

fn closing_quote(input: &str) -> Option<usize> {
    let mut chars = input.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '"' => return Some(at + 1),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens<'s>(source: &'s str, filename: &str) -> Vec<(Kind, &'s str)> {
        let path = RepoRelativePath::parse(filename).unwrap();
        let mut diff = SourceDiff::head_only(source);
        diff.highlight(&path, None, Some(source));
        let mut result = Vec::new();
        assert_eq!(diff.lines.len(), source.lines().count());
        for (row, line) in diff.lines.iter().zip(source.lines()) {
            assert_eq!(row.text, line);
            let mut end = 0;
            for span in &row.syntax {
                assert!(span.bytes.start >= end);
                end = span.bytes.end;
                result.push((span.kind, span.bytes.slice_utf8(line).unwrap()));
            }
        }
        result
    }

    #[test]
    fn both_program_extensions_keep_words_numbers_and_resources_separate() {
        let text = concat!(
            "eVery 20G+1 ticks do\r\n",
            "  input 12 sfm:item:*:copper_ingot from chest\n",
            "  IF a HAS >= 8 fluid::water THEN\n",
            "    OUTPUT *ingot* WITH #forge:ingots/copper TO drawer\n",
            "  end\nEND"
        );
        let spans = tokens(text, "sample.SfML");
        assert_eq!(spans, tokens(text, "old.sfm"));
        assert_eq!(tokens(text, "unknown.sample"), []);
        assert_eq!(
            spans,
            vec![
                (Kind::Keyword, "eVery"),
                (Kind::Number, "20G"),
                (Kind::Keyword, "+"),
                (Kind::Number, "1"),
                (Kind::Field, "ticks"),
                (Kind::Keyword, "do"),
                (Kind::Keyword, "input"),
                (Kind::Number, "12"),
                (Kind::Field, "sfm:item:*:copper_ingot"),
                (Kind::Keyword, "from"),
                (Kind::Keyword, "IF"),
                (Kind::Keyword, "HAS"),
                (Kind::Type, ">="),
                (Kind::Number, "8"),
                (Kind::Field, "fluid::water"),
                (Kind::Keyword, "THEN"),
                (Kind::Keyword, "OUTPUT"),
                (Kind::Field, "*ingot*"),
                (Kind::Keyword, "WITH"),
                (Kind::Attribute, "#forge:ingots/copper"),
                (Kind::Keyword, "TO"),
                (Kind::Keyword, "end"),
                (Kind::Keyword, "END"),
            ]
        );
    }

    #[test]
    fn escaped_quotes_comments_and_incomplete_strings_keep_utf8_anchors() {
        let text = "NAME \"α \\\"--\\\" 🍒\r\n\r\nβ\"-- END\r\nINPUT \"é 🦀\\";
        assert_eq!(
            tokens(text, "note.sfml"),
            [
                (Kind::Type, "NAME"),
                (Kind::Literal, "\"α \\\"--\\\" 🍒"),
                (Kind::Literal, "β\""),
                (Kind::Comment, "-- END"),
                (Kind::Keyword, "INPUT"),
                (Kind::Literal, "\"é 🦀\\"),
            ]
        );
        assert_eq!(
            tokens("endless 🍎if_name -- \"\nEND", "task.sfm"),
            [(Kind::Comment, "-- \""), (Kind::Keyword, "END"),]
        );
    }

    #[test]
    fn pathological_input_stops_styling_at_whole_lines_without_truncating_source() {
        let path = RepoRelativePath::parse("dense.sfm").unwrap();
        let line = "+".repeat(MAX_LINE_SPANS);
        let text = format!("INPUT\n{line}+\nEND");
        let mut diff = SourceDiff::head_only(&text);
        diff.highlight(&path, None, Some(&text));
        assert_eq!(diff.lines.len(), 3);
        assert_eq!(diff.lines[0].syntax.len(), 1);
        assert_eq!(diff.lines[1].syntax, []);
        assert_eq!(diff.lines[1].text, format!("{line}+"));
        assert_eq!(diff.lines[2].text, "END");
        assert_eq!(diff.lines[2].syntax, []);

        let many = format!("{line}\n").repeat(MAX_SIDE_SPANS / MAX_LINE_SPANS + 1);
        let colored = rows(&path, &many);
        assert_eq!(colored.len(), MAX_SIDE_SPANS / MAX_LINE_SPANS);
        assert_eq!(colored.iter().map(Vec::len).sum::<usize>(), MAX_SIDE_SPANS);
    }

    #[test]
    fn recognizes_valid_projection_tags_without_interpreting_quoted_examples() {
        let path = "core-liquid-template/guide.sfml";
        let text = "{% if features.dev_core %}\nEVERY 20 TICKS DO\nEND\n{% endif %}";
        let tags = tokens(text, path);
        assert!(tags.contains(&(Kind::TemplateArgument, "features.dev_core")));
        assert!(tags.contains(&(Kind::Template, "{% endif %}")));
        let example = "NAME \"\n{% if test %}\n{% endif %}\n\"";
        let example = tokens(example, path);
        assert!(example.contains(&(Kind::Literal, "{% if test %}")));
    }
}
