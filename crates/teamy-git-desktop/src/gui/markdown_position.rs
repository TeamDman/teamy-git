use super::SourceNavigator;
use super::markdown_target::MarkdownTarget;
use crate::document::DocumentBlock;
use crate::document::DocumentNavigation;
use crate::document::SourceDiff;
use eframe::egui::Vec2;
use std::mem;

/// Scroll history and one-shot targets belong to the rendered page, separate
/// from the old/new sides of a source diff.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct MarkdownPosition {
    pub heading: Option<usize>,
    /// Source byte to reveal within a block when navigating in both panes.
    pub source: Option<usize>,
    /// Removed lines are absent from head text. Follow their marker instead.
    pub deletion: Option<usize>,
    pub deletion_visible: bool,
    pub offset: f32,
    pub restore: bool,
    pub target: Option<MarkdownTarget>,
    last_size: Option<Vec2>,
    text_scale: f32,
    reveal: bool,
}

impl MarkdownPosition {
    pub fn scale_to(&mut self, scale: f32) {
        let previous = mem::replace(&mut self.text_scale, scale);
        if previous > 0. && (scale - previous).abs() > f32::EPSILON && !self.reveal {
            self.offset *= scale / previous;
            self.restore = true;
        }
    }
    pub fn follow_cursor(&mut self, navigator: &SourceNavigator, diff: &SourceDiff) {
        self.follow_source(navigator.head_byte(diff));
        if self.source.is_none()
            && let Some(line) = navigator.row.and_then(|row| diff.lines.get(row))
            && line.head_line.is_none()
        {
            self.deletion = line.base_line;
            self.reveal = self.deletion.is_some();
        }
    }

    pub fn follow_source(&mut self, byte: Option<usize>) {
        self.deletion = None;
        self.deletion_visible = false;
        self.source = byte;
        self.target = None;
        self.heading = None;
        self.restore = false;
        self.reveal = byte.is_some();
    }

    /// Reflow a target that was still on screen. Once the reader scrolls it
    /// out of sight, changing the window size must not pull it back.
    pub fn prepare(
        &mut self,
        blocks: &[DocumentBlock],
        navigation: &DocumentNavigation,
        size: Vec2,
    ) -> bool {
        if self.target.is_none() {
            self.target = if let Some(byte) = self.source {
                MarkdownTarget::at_byte(blocks, byte)
            } else {
                self.heading
                    .and_then(|n| navigation.headings.get(n.checked_sub(1)?))
                    .map(|heading| MarkdownTarget::heading(heading.block))
            };
        }
        let changed = self
            .last_size
            .replace(size)
            .is_some_and(|previous| (previous - size).length_sq() > 1.);
        let requested = mem::take(&mut self.reveal);
        if self.deletion.is_some() {
            return requested || (changed && self.deletion_visible);
        }
        self.target
            .is_some_and(|target| requested || (changed && target.visible))
    }

    pub fn jump(heading: Option<usize>) -> Self {
        Self {
            heading,
            reveal: heading.is_some(),
            restore: heading.is_none(),
            ..Self::default()
        }
    }
}
