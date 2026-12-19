use crate::domain::ByteRange;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CharSpanMapping {
    Verified(ByteRange),
    Ambiguous { reason: String },
}

impl CharSpanMapping {
    pub(super) fn literal(text: &str, start: usize) -> impl Iterator<Item = Self> {
        text.char_indices().map(move |(offset, ch)| {
            let start = start + offset;
            Self::Verified(ByteRange {
                start,
                end: start + ch.len_utf8(),
            })
        })
    }

    fn atomic(range: Range<usize>) -> Self {
        Self::Verified(ByteRange {
            start: range.start,
            end: range.end,
        })
    }

    fn ambiguous(text: &str, reason: &str) -> Vec<Self> {
        vec![
            Self::Ambiguous {
                reason: reason.into()
            };
            text.chars().count()
        ]
    }

    pub(super) fn text(source: &str, range: Range<usize>, text: &str, prose: bool) -> Vec<Self> {
        let raw = &source[range.clone()];
        if raw == text {
            let mut spans: Vec<_> = Self::literal(text, range.start).collect();
            // pulldown-cmark omits the escape introducer and can coalesce the
            // punctuation with subsequent text. An odd run leaves one unpaired slash.
            if prose
                && raw.as_bytes().first().is_some_and(u8::is_ascii_punctuation)
                && source.as_bytes()[..range.start]
                    .iter()
                    .rev()
                    .take_while(|&&b| b == b'\\')
                    .count()
                    % 2
                    == 1
                && let Some(Self::Verified(first)) = spans.first_mut()
            {
                first.start -= 1;
            }
            return spans;
        }
        let entity = raw.len() >= 3
            && raw.starts_with('&')
            && raw.ends_with(';')
            && !raw[1..raw.len() - 1].contains(['&', ';', ' ', '\t', '\r', '\n']);
        if text.chars().count() == 1 && (raw.strip_prefix('\\') == Some(text) || entity) {
            return vec![Self::atomic(range)];
        }
        Self::ambiguous(
            text,
            "Markdown text transformation has no exact source span",
        )
    }

    pub(super) fn code(raw: &str, start: usize, text: &str) -> Vec<Self> {
        let k = raw.bytes().take_while(|&b| b == b'`').count();
        if k > 0 && k <= raw.len() / 2 && raw.bytes().rev().take_while(|&b| b == b'`').count() == k
        {
            let inner = &raw[k..raw.len() - k];
            let trim = usize::from(
                inner.len() >= 2
                    && inner.starts_with(' ')
                    && inner.ends_with(' ')
                    && inner.bytes().any(|b| b != b' '),
            );
            if &inner[trim..inner.len() - trim] == text {
                return Self::literal(text, start + k + trim).collect();
            }
        }
        Self::ambiguous(text, "inline code differs from its source")
    }

    pub(super) fn line_break(raw: &str, range: Range<usize>, hard: bool) -> Vec<Self> {
        if raw.contains('\n')
            && raw
                .bytes()
                .all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n') || hard && b == b'\\')
        {
            vec![Self::atomic(range)]
        } else {
            Self::ambiguous(" ", "unverified Markdown line break")
        }
    }

    pub(super) fn overlaps(&self, range: &ByteRange) -> bool {
        matches!(self, Self::Verified(span) if span.overlaps(range))
    }
}
