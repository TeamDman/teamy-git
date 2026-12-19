use super::CharSpanMapping;
use super::DocumentBlockKind;
use super::StyledRun;
use super::TextStyle;
use crate::domain::AnchorResolutionError as Error;
use crate::domain::BaseDeletionIndicator;
use crate::domain::ByteRange;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentBlock {
    pub kind: DocumentBlockKind,
    /// Byte offset for navigating to this passage. Only verified character
    /// mappings can be used to create a comment anchor.
    pub source_start: usize,
    pub text: String,
    pub runs: Vec<StyledRun>,
    pub char_mappings: Vec<CharSpanMapping>,
    pub added_char_mask: Vec<bool>,
    pub deletions_before: Vec<BaseDeletionIndicator>,
}

impl DocumentBlock {
    pub(super) fn new(kind: DocumentBlockKind) -> Self {
        Self {
            kind,
            source_start: 0,
            text: String::new(),
            runs: vec![],
            char_mappings: vec![],
            added_char_mask: vec![],
            deletions_before: vec![],
        }
    }

    pub(super) fn push(
        &mut self,
        text: &str,
        style: TextStyle,
        mappings: impl IntoIterator<Item = CharSpanMapping>,
    ) {
        self.text.push_str(text);
        self.char_mappings.extend(mappings);
        if let Some(run) = self.runs.last_mut().filter(|run| run.style == style) {
            run.text.push_str(text);
        } else {
            self.runs.push(StyledRun {
                text: text.into(),
                style,
            });
        }
    }

    /// # Errors
    /// Rejects empty, out-of-bounds, ambiguous or nonmonotonic selections.
    pub fn resolve_selection(
        &self,
        char_range: Range<usize>,
    ) -> Result<(ByteRange, String), Error> {
        if char_range.is_empty() {
            return Err(Error::EmptySelection);
        }
        let selected = self
            .char_mappings
            .get(char_range.clone())
            .ok_or(Error::OutOfBounds {
                requested_start: char_range.start,
                requested_end: char_range.end,
                available_chars: self.char_mappings.len(),
            })?;
        let mut first = None;
        let mut end = 0;
        for mapping in selected {
            match mapping {
                CharSpanMapping::Ambiguous { reason } => {
                    return Err(Error::AmbiguousSourceMapping {
                        reason: reason.clone(),
                        plain_source_fallback_available: true,
                    });
                }
                CharSpanMapping::Verified(span) => {
                    if span.start < end {
                        return Err(Error::NonMonotonicSourceSpans);
                    }
                    if span.is_empty() {
                        return Err(Error::InvalidByteRange {
                            detail: "empty character span".into(),
                        });
                    }
                    first.get_or_insert(span.start);
                    end = span.end;
                }
            }
        }
        let range = ByteRange::new(first.ok_or(Error::EmptySelection)?, end).map_err(|e| {
            Error::InvalidByteRange {
                detail: e.to_string(),
            }
        })?;
        Ok((
            range,
            self.text
                .chars()
                .skip(char_range.start)
                .take(char_range.len())
                .collect(),
        ))
    }

    #[must_use]
    pub fn char_is_in_byte_range(&self, char_index: usize, range: &ByteRange) -> bool {
        self.char_mappings
            .get(char_index)
            .is_some_and(|m| m.overlaps(range))
    }

    #[must_use]
    pub fn overlaps_byte_range(&self, range: &ByteRange) -> bool {
        self.char_mappings.iter().any(|m| m.overlaps(range))
    }

    #[must_use]
    pub fn has_added_chars(&self) -> bool {
        self.added_char_mask.contains(&true)
    }

    #[must_use]
    pub fn first_verified_byte(&self) -> Option<usize> {
        self.char_mappings.iter().find_map(|m| match m {
            CharSpanMapping::Verified(span) => Some(span.start),
            CharSpanMapping::Ambiguous { .. } => None,
        })
    }
}

#[test]
fn rejects_invalid_selections() {
    let mut block = DocumentBlock::new(DocumentBlockKind::Paragraph);
    block.push("ab", TextStyle::Body, CharSpanMapping::literal("ab", 4));
    assert_eq!(block.resolve_selection(1..1), Err(Error::EmptySelection));
    assert!(matches!(
        block.resolve_selection(1..3),
        Err(Error::OutOfBounds {
            available_chars: 2,
            ..
        })
    ));
    block.char_mappings.reverse();
    assert_eq!(
        block.resolve_selection(0..2),
        Err(Error::NonMonotonicSourceSpans)
    );
}
