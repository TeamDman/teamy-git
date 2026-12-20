use crate::document::FindHit;
use crate::domain::ByteRange;
use crate::domain::DiffLine;
use crate::domain::DiffSide;
use crate::domain::JarKind;
use crate::domain::RepoRelativePath;
use facet::Facet;
use std::fmt;

#[derive(Clone, Facet, PartialEq, Eq)]
pub struct SearchMatch {
    pub number: usize,
    pub path: RepoRelativePath,
    /// If present, lines refer to the default generated listing. Blob ranges are absent.
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub listing: Option<JarKind>,
    pub base_line: Option<usize>,
    pub head_line: Option<usize>,
    pub column: usize,
    pub line_bytes: ByteRange,
    #[facet(default, skip_serializing_if = Option::is_none)]
    pub base_bytes: Option<ByteRange>,
    pub head_bytes: Option<ByteRange>,
    pub preview: String,
    pub preview_bytes: ByteRange,
}

impl fmt::Debug for SearchMatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SearchMatch")
            .field("number", &self.number)
            .field("path", &self.path)
            .field("head_line", &self.head_line)
            .field("base_line", &self.base_line)
            .field("column", &self.column)
            .finish_non_exhaustive()
    }
}

impl SearchMatch {
    /// Use the side requested by the search for shared context.
    /// Both-sides searches prefer the head, then fall back to the base.
    #[must_use]
    pub fn location(&self, side: Option<DiffSide>) -> Option<(DiffSide, usize)> {
        match side {
            Some(DiffSide::Base) => Some((DiffSide::Base, self.base_line?)),
            Some(DiffSide::Head) => Some((DiffSide::Head, self.head_line?)),
            None => self
                .head_line
                .map(|n| (DiffSide::Head, n))
                .or_else(|| self.base_line.map(|n| (DiffSide::Base, n))),
        }
    }

    pub(super) fn new(
        number: usize,
        path: &RepoRelativePath,
        listing: Option<JarKind>,
        line: &DiffLine,
        hit: FindHit,
    ) -> Self {
        let matched_bytes = |offset: ByteRange| ByteRange {
            start: offset.start + hit.bytes.start,
            end: offset.start + hit.bytes.end,
        };
        let (preview, preview_bytes) = Self::excerpt(&line.text, hit.bytes);
        Self {
            number,
            path: path.clone(),
            listing,
            base_line: line.base_line,
            head_line: line.head_line,
            column: hit.column,
            line_bytes: hit.bytes,
            base_bytes: line.base_bytes.map(matched_bytes),
            head_bytes: line.head_bytes.map(matched_bytes),
            preview,
            preview_bytes,
        }
    }

    fn excerpt(text: &str, bytes: ByteRange) -> (String, ByteRange) {
        let start = bytes.start;
        let left = text[..start]
            .char_indices()
            .rev()
            .nth(29)
            .map_or(0, |(i, _)| i);
        let right = text[start..]
            .char_indices()
            .nth(100)
            .map_or(text.len(), |(i, _)| start + i);
        let mut result = String::new();
        if left > 0 {
            result.push('…');
        }
        let preview_bytes = ByteRange {
            start: result.len() + start - left,
            end: result.len() + bytes.end.min(right) - left,
        };
        result.push_str(&text[left..right]);
        if right < text.len() {
            result.push('…');
        }
        (result, preview_bytes)
    }
}
