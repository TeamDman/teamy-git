use crate::document::CharSpanMapping;
use crate::document::DocumentBlock;

/// A visual location, never a comment anchor. Hidden Markdown syntax can
/// reveal a nearby glyph even when it has no verified text mapping.
#[derive(Clone, Copy, Debug)]
pub(super) struct MarkdownTarget {
    pub block: usize,
    pub character: usize,
    pub visible: bool,
}

impl MarkdownTarget {
    pub fn heading(block: usize) -> Self {
        Self {
            block,
            character: 0,
            visible: false,
        }
    }

    pub fn at_byte(blocks: &[DocumentBlock], byte: usize) -> Option<Self> {
        let block = blocks
            .partition_point(|b| b.source_start <= byte)
            .saturating_sub(1);
        let mappings = &blocks.get(block)?.char_mappings;
        let character = mappings
            .iter()
            .position(|m| matches!(m, CharSpanMapping::Verified(span) if span.end > byte))
            .unwrap_or(mappings.len());
        Some(Self {
            block,
            character,
            visible: false,
        })
    }
}
