use super::DocumentBlock;
use super::DocumentLink;
use super::DocumentNavigation;
use super::LinkTarget;
use super::SourceLineIndex;
use crate::domain::ByteRange;
use crate::domain::RepoRelativePath;
use std::ops::Range;

pub(super) struct PendingLink {
    destination: String,
    bytes: ByteRange,
    start_char: usize,
    label_byte: usize,
}

impl PendingLink {
    pub(super) fn begin(
        active: Option<&(usize, DocumentBlock)>,
        destination: &str,
        raw: Range<usize>,
        budget: &mut usize,
        nav: &mut DocumentNavigation,
    ) -> Option<Self> {
        // Reference-style Markdown can reuse a very long URL many times.
        // Bound expanded metadata independently of the source length.
        if destination.len() > *budget || nav.links.len() >= 10_000 || nav.links_truncated {
            nav.links_truncated = true;
            return None;
        }
        *budget -= destination.len();
        Some(Self {
            destination: destination.to_owned(),
            bytes: ByteRange {
                start: raw.start,
                end: raw.end,
            },
            start_char: active.map_or(0, |(_, block)| block.char_mappings.len()),
            label_byte: active.map_or(0, |(_, block)| block.text.len()),
        })
    }

    pub(super) fn finish(
        self,
        nav: &mut DocumentNavigation,
        lines: &SourceLineIndex,
        path: &RepoRelativePath,
        block: usize,
        passage: &DocumentBlock,
    ) {
        let Some(label) = passage
            .text
            .get(self.label_byte..)
            .filter(|label| !label.is_empty())
        else {
            return;
        };
        nav.links.push(DocumentLink {
            number: nav.links.len() + 1,
            line: lines.line_for_byte(self.bytes.start),
            source_bytes: self.bytes,
            block,
            start_char: self.start_char,
            end_char: passage.char_mappings.len(),
            label: label.to_owned(),
            target: LinkTarget::parse(path, &self.destination),
            destination: self.destination,
        });
    }
}
