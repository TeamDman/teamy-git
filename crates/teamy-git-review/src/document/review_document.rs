use super::BaseSource;
use super::CharSpanMapping as Mapping;
use super::DocumentBlock;
use super::DocumentBlockKind as Kind;
use super::DocumentContentState as State;
use super::DocumentNavigation;
use super::PendingLink;
use super::SourceDiff;
use super::SourceLineIndex;
use super::TextStyle;
use crate::domain::AnchorResolutionError as Error;
use crate::domain::AnchorText;
use crate::domain::BaseDeletionIndicator;
use crate::domain::BlobId;
use crate::domain::ByteRange;
use crate::domain::ClassDisplay;
use crate::domain::ComparisonIdentity;
use crate::domain::DiffSide;
use crate::domain::JarChange;
use crate::domain::LineRange;
use crate::domain::NonAnchorableReason;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewAnchor;
use crate::domain::ReviewSource;
use pulldown_cmark::Event;
use pulldown_cmark::Options;
use pulldown_cmark::Parser;
use pulldown_cmark::Tag;
use pulldown_cmark::TagEnd;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewDocument {
    pub path: RepoRelativePath,
    pub old_path: Option<RepoRelativePath>,
    pub blob_id: Option<BlobId>,
    pub(crate) base: Option<BaseSource>,
    pub render_mode: RenderMode,
    pub state: State,
    pub navigation: DocumentNavigation,
    pub jar: Option<JarChange>,
    pub class: Option<Box<ClassDisplay>>,
    pub source_diff: Option<SourceDiff>,
}

impl ReviewDocument {
    /// Diff rows own the source presentation. Retain the pinned text for
    /// byte anchors without a second copy and a mapping for every glyph.
    pub(crate) fn raw_source(
        path: RepoRelativePath,
        old_path: Option<RepoRelativePath>,
        blob_id: BlobId,
        source: String,
        added_lines: &[LineRange],
    ) -> Self {
        let added_byte_ranges = if added_lines.is_empty() {
            vec![]
        } else {
            SourceLineIndex::new(&source).project_line_ranges(added_lines)
        };
        Self {
            path,
            old_path,
            blob_id: Some(blob_id),
            render_mode: RenderMode::PlainSource,
            navigation: DocumentNavigation::default(),
            base: None,
            source_diff: None,
            jar: None,
            class: None,
            state: State::Anchorable {
                source,
                added_byte_ranges,
                blocks: vec![],
                trailing_deletions: vec![],
            },
        }
    }

    #[must_use]
    pub fn from_utf8(
        path: RepoRelativePath,
        old_path: Option<RepoRelativePath>,
        blob_id: BlobId,
        source: String,
        added_lines: &[LineRange],
        deletions: &[BaseDeletionIndicator],
        render_mode: RenderMode,
    ) -> Self {
        let index = SourceLineIndex::new(&source);
        let mut added_byte_ranges = index.project_line_ranges(added_lines);
        added_byte_ranges.sort_by_key(|span| span.start);
        // Keep ends monotone even when callers supply overlapping added lines.
        added_byte_ranges.dedup_by(|next, prev| {
            if next.start < prev.end {
                prev.end = prev.end.max(next.end);
                true
            } else {
                false
            }
        });
        let mut navigation = DocumentNavigation::default();
        let positioned = match render_mode {
            RenderMode::PlainSource => Self::plain(&source, &index),
            RenderMode::RenderedMarkdown | RenderMode::SplitMarkdown => {
                Self::markdown(&source, &path, &index, &mut navigation)
            }
        };
        let (starts, mut blocks): (Vec<_>, Vec<_>) = positioned.into_iter().unzip();
        for (&start, block) in starts.iter().zip(&mut blocks) {
            block.source_start = start;
            block.added_char_mask = block
                .char_mappings
                .iter()
                .map(|m| {
                    let Mapping::Verified(span) = m else {
                        return false;
                    };
                    let first = added_byte_ranges.partition_point(|r| r.end <= span.start);
                    added_byte_ranges
                        .get(first)
                        .is_some_and(|r| span.overlaps(r))
                })
                .collect();
        }
        let mut trailing_deletions = vec![];
        for indicator in deletions {
            let next = starts
                .partition_point(|&start| index.line_for_byte(start) <= indicator.head_anchor_line);
            if let Some(block) = blocks.get_mut(next) {
                block.deletions_before.push(*indicator);
            } else {
                trailing_deletions.push(*indicator);
            }
        }
        Self {
            path,
            old_path,
            blob_id: Some(blob_id),
            base: None,
            source_diff: None,
            jar: None,
            class: None,
            navigation,
            render_mode,
            state: State::Anchorable {
                source,
                added_byte_ranges,
                blocks,
                trailing_deletions,
            },
        }
    }

    #[must_use]
    pub fn non_anchorable(
        path: RepoRelativePath,
        old_path: Option<RepoRelativePath>,
        blob_id: Option<BlobId>,
        reason: NonAnchorableReason,
        byte_len: usize,
        render_mode: RenderMode,
    ) -> Self {
        Self {
            path,
            old_path,
            blob_id,
            render_mode,
            state: State::NonAnchorable { reason, byte_len },
            navigation: DocumentNavigation::default(),
            base: None,
            source_diff: None,
            jar: None,
            class: None,
        }
    }

    fn plain(source: &str, index: &SourceLineIndex) -> Vec<(usize, DocumentBlock)> {
        (1..=index.line_count())
            .filter_map(|line_number| {
                let span = index.line_byte_range(line_number)?;
                let line = &source[span.start..span.end];
                let text = line
                    .strip_suffix("\r\n")
                    .or_else(|| line.strip_suffix('\n'))
                    .unwrap_or(line);
                let mut block = DocumentBlock::new(Kind::PlainLine { line_number });
                block.push(text, TextStyle::Body, Mapping::literal(text, span.start));
                Some((span.start, block))
            })
            .collect()
    }

    fn style(tag: &Tag<'_>) -> Option<TextStyle> {
        match tag {
            Tag::Strong => Some(TextStyle::Strong),
            Tag::Emphasis => Some(TextStyle::Emphasis),
            Tag::Strikethrough => Some(TextStyle::Strikethrough),
            Tag::Link { .. } => Some(TextStyle::Link),
            _ => None,
        }
    }

    fn kind(tag: &Tag<'_>) -> Option<Kind> {
        match tag {
            Tag::Heading { level, .. } => Some(Kind::Heading {
                level: *level as u8,
            }),
            Tag::CodeBlock(_) => Some(Kind::CodeBlock),
            Tag::Item => Some(Kind::ListItem),
            Tag::BlockQuote(_) => Some(Kind::BlockQuote),
            Tag::Paragraph => Some(Kind::Paragraph),
            _ => None,
        }
    }

    pub(crate) fn markdown_navigation(path: &RepoRelativePath, source: &str) -> DocumentNavigation {
        let mut navigation = DocumentNavigation::default();
        Self::markdown(source, path, &SourceLineIndex::new(source), &mut navigation);
        navigation
    }

    fn markdown(
        source: &str,
        path: &RepoRelativePath,
        index: &SourceLineIndex,
        navigation: &mut DocumentNavigation,
    ) -> Vec<(usize, DocumentBlock)> {
        let options =
            Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS;
        let mut blocks = vec![];
        let mut active = None;
        let mut containers = Vec::new();
        let mut styles = Vec::new();
        let mut images = 0usize;
        let mut columns = 0;
        let mut header = false;
        let mut pending = None;
        let mut link_budget = 4 * 1024 * 1024;
        for (event, range) in Parser::new_ext(source, options).into_offset_iter() {
            match event {
                Event::Start(Tag::Image { .. }) => images += 1,
                Event::End(TagEnd::Image) => images -= 1,
                _ if images > 0 => {}
                Event::Start(Tag::Table(alignments)) => columns = alignments.len(),
                Event::Start(Tag::TableHead) => header = true,
                Event::End(TagEnd::TableHead) => header = false,
                Event::Start(Tag::TableCell) => {
                    let kind = Kind::TableCell { columns, header };
                    containers.push((TagEnd::TableCell, kind, range.start));
                    // An empty middle cell must still occupy a column. Its
                    // neighbours never acquire any of its byte positions.
                    active = Some((range.start, DocumentBlock::new(kind)));
                }
                Event::Start(tag) => {
                    if let Tag::Link { dest_url, .. } = &tag {
                        pending = PendingLink::begin(
                            active.as_ref(),
                            dest_url,
                            range.clone(),
                            &mut link_budget,
                            navigation,
                        );
                    }
                    if let Some(style) = Self::style(&tag) {
                        styles.push(style);
                    }
                    if let Some(kind) = Self::kind(&tag) {
                        if let Some(previous) = active.take() {
                            blocks.push(previous);
                        }
                        containers.push((tag.to_end(), kind, range.start));
                    }
                }
                Event::End(end) => {
                    if end == TagEnd::Link
                        && let Some(link) = pending.take()
                        && let Some((_, block)) = &active
                    {
                        link.finish(navigation, index, path, blocks.len(), block);
                    }
                    if matches!(
                        end,
                        TagEnd::Strong | TagEnd::Emphasis | TagEnd::Strikethrough | TagEnd::Link
                    ) {
                        styles.pop();
                    }
                    if containers.last().is_some_and(|(tag, _, _)| *tag == end) {
                        if let Some(previous) = active.take() {
                            blocks.push(previous);
                        }
                        containers.pop();
                    }
                }
                Event::Text(_) | Event::Code(_) | Event::SoftBreak | Event::HardBreak => {
                    let kind = containers
                        .iter()
                        .rev()
                        .map(|(_, kind, _)| *kind)
                        .find(|&kind| kind != Kind::Paragraph)
                        .unwrap_or(Kind::Paragraph);
                    let start = containers.last().map_or(range.start, |entry| entry.2);
                    let (_, block) =
                        active.get_or_insert_with(|| (start, DocumentBlock::new(kind)));
                    let style = styles.last().copied().unwrap_or(TextStyle::Body);
                    Self::append_event(block, source, event, range, style);
                }
                _ => {}
            }
        }
        blocks.extend(active);
        navigation.index_headings(&blocks, index);
        blocks
    }

    fn append_event(
        block: &mut DocumentBlock,
        source: &str,
        event: Event<'_>,
        range: Range<usize>,
        style: TextStyle,
    ) {
        let raw = &source[range.clone()];
        match event {
            Event::Text(text) => {
                let prose = block.kind != Kind::CodeBlock;
                block.push(
                    &text,
                    if prose { style } else { TextStyle::Code },
                    Mapping::text(source, range, &text, prose),
                );
            }
            Event::Code(text) => block.push(
                &text,
                TextStyle::Code,
                Mapping::code(raw, range.start, &text),
            ),
            Event::HardBreak => block.push("\n", style, Mapping::line_break(raw, range, true)),
            Event::SoftBreak => block.push(" ", style, Mapping::line_break(raw, range, false)),
            _ => {}
        }
    }

    /// # Errors
    /// Rejects unavailable blocks, unverified selections and invalid UTF-8 ranges.
    pub fn build_anchor(
        &self,
        source_meta: ReviewSource,
        comparison: ComparisonIdentity,
        block_index: usize,
        char_range: Range<usize>,
    ) -> Result<ReviewAnchor, Error> {
        let blocks = match &self.state {
            State::Anchorable { blocks, .. } => blocks,
            State::NonAnchorable { reason, .. } => {
                return Err(Error::NonAnchorableDocument { reason: *reason });
            }
        };
        if self.render_mode == RenderMode::PlainSource
            && let Some(diff) = &self.source_diff
        {
            // Source block indices count head lines. A deletion can share a
            // display row with a head line or precede it in unified layout.
            let line = diff
                .lines
                .iter()
                .filter(|line| line.head_line.is_some())
                .nth(block_index);
            if line.is_some() && char_range.is_empty() {
                return Err(Error::EmptySelection);
            }
            let bytes = line
                .and_then(|line| line.head_selection(char_range.clone()))
                .ok_or_else(|| Error::OutOfBounds {
                    requested_start: char_range.start,
                    requested_end: char_range.end,
                    available_chars: line.map_or(0, |l| l.text.chars().count()),
                })?;
            return self.build_anchor_from_byte_range(source_meta, comparison, bytes);
        }
        let block = blocks.get(block_index).ok_or(Error::OutOfBounds {
            requested_start: char_range.start,
            requested_end: char_range.end,
            available_chars: 0,
        })?;
        let (bytes, quote) = block.resolve_selection(char_range)?;
        let mut anchor = self.build_anchor_from_byte_range(source_meta, comparison, bytes)?;
        anchor.rendered_quote = quote;
        Ok(anchor)
    }

    /// Uses the exact source text as the quote for a direct byte selection.
    /// # Errors
    /// Rejects unavailable content, invalid ranges or missing blob identity.
    pub fn build_anchor_from_byte_range(
        &self,
        source_meta: ReviewSource,
        comparison: ComparisonIdentity,
        byte_range: ByteRange,
    ) -> Result<ReviewAnchor, Error> {
        self.build_source_anchor(source_meta, comparison, DiffSide::Head, byte_range)
    }

    #[must_use]
    pub fn blob_for(&self, side: DiffSide) -> Option<&BlobId> {
        match side {
            DiffSide::Head => self.blob_id.as_ref(),
            DiffSide::Base => self.base.as_ref().map(|base| &base.blob_id),
        }
    }

    /// # Errors
    /// Rejects selections outside the chosen pinned text, including missing
    /// sides and ranges that split a Unicode character.
    pub fn build_source_anchor(
        &self,
        source_meta: ReviewSource,
        comparison: ComparisonIdentity,
        side: DiffSide,
        byte_range: ByteRange,
    ) -> Result<ReviewAnchor, Error> {
        let head = || match &self.state {
            State::Anchorable { source, .. } => Ok(source.as_str()),
            State::NonAnchorable { reason, .. } => {
                Err(Error::NonAnchorableDocument { reason: *reason })
            }
        };
        let (blob_id, text) = match side {
            DiffSide::Head => {
                let text = head()?;
                (
                    self.blob_id.as_ref().ok_or(Error::NonAnchorableDocument {
                        reason: NonAnchorableReason::DeletedOnHead,
                    })?,
                    text,
                )
            }
            DiffSide::Base => {
                let base = self.base.as_ref().ok_or_else(|| Error::InvalidByteRange {
                    detail: "This file has no UTF-8 base text.".into(),
                })?;
                (
                    &base.blob_id,
                    match &base.text {
                        Some(text) => text.as_str(),
                        None => head()?,
                    },
                )
            }
        };
        AnchorText {
            path: &self.path,
            old_path: self.old_path.as_ref(),
            side,
            blob_id,
            text,
        }
        .resolve(source_meta, comparison, byte_range)
    }
}
