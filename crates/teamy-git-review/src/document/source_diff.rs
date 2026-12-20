use crate::domain::BaseDeletionIndicator;
use crate::domain::ByteRange;
use crate::domain::ChangedFile;
use crate::domain::DiffLine;
use crate::domain::DiffRow;
use crate::domain::DiffSide;
use crate::domain::GitFileMode;
use crate::domain::LineEnding;
use crate::domain::LineRange;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SourceDiff {
    pub base_text_unavailable: bool,
    pub lines: Vec<DiffLine>,
    /// Zero-based row indices of the start of each contiguous change.
    pub changes: Vec<usize>,
    pub max_columns: usize,
    pub aligned_crlf_lines: usize,
    pub added_line_count: usize,
    pub deleted_line_count: usize,
}

impl SourceDiff {
    pub(crate) fn head_only(head: &str) -> Self {
        Self::one_side(head, DiffSide::Head)
    }

    pub(crate) fn one_side(source: &str, side: DiffSide) -> Self {
        let head = side == DiffSide::Head;
        let mut result = Self {
            base_text_unavailable: head,
            ..Self::default()
        };
        let mut offset = 0;
        for (i, raw) in source.split_inclusive('\n').enumerate() {
            let (text, ending) = LineEnding::split(raw);
            let bytes = (!text.is_empty()).then_some(ByteRange {
                start: offset,
                end: offset + text.len(),
            });
            result.push(DiffLine {
                base_line: (!head).then_some(i + 1),
                base_bytes: bytes.filter(|_| !head),
                head_line: head.then_some(i + 1),
                head_bytes: bytes.filter(|_| head),
                text: text.into(),
                ending,
                base_ending: None,
                syntax: Vec::new(),
                inline: None,
            });
            offset += raw.len();
        }
        result
    }
    /// Reuse the same line ranges that power path statistics and Markdown.
    /// The old text is only needed to display deletions. Identical blobs
    /// (e.g. exact renames) never need a second read.
    pub(crate) fn build(file: &ChangedFile, base: &str, head: &str) -> Self {
        Self::from_hunks(
            base,
            head,
            &file.added_lines,
            &file.deletions,
            file.base_mode.is_some_and(GitFileMode::is_regular_file),
        )
    }

    pub(crate) fn from_hunks(
        base: &str,
        head: &str,
        additions: &[LineRange],
        deletions: &[BaseDeletionIndicator],
        base_bytes: bool,
    ) -> Self {
        let mut result = Self::default();
        let mut removed = deletions.iter().peekable();
        let mut added = additions.iter().peekable();
        let mut offset = 0;
        let mut old_number = 1;
        // A matched line may have different CRLF and LF lengths. Advance
        // each cursor by its own raw length. An exact rename reuses the
        // head content because it has no separate base read.
        let mut base_offset = 0;
        let before: Vec<_> = base.split_inclusive('\n').collect();
        let mut after = head.split_inclusive('\n');
        for anchor in 0.. {
            while let Some(deletion) = removed.next_if(|d| d.head_anchor_line == anchor) {
                for n in deletion.base_lines.start_line..=deletion.base_lines.end_line {
                    let (text, ending) = LineEnding::split(before[n - 1]);
                    result.push(DiffLine {
                        base_line: Some(n),
                        head_line: None,
                        base_bytes: (base_bytes && !text.is_empty()).then_some(ByteRange {
                            start: base_offset,
                            end: base_offset + text.len(),
                        }),
                        head_bytes: None,
                        text: text.into(),
                        ending,
                        base_ending: None,
                        syntax: Vec::new(),
                        inline: None,
                    });
                    base_offset += before[n - 1].len();
                    old_number += 1;
                }
            }
            let Some(raw) = after.next() else { break };
            let line = anchor + 1;
            while added.next_if(|range| range.end_line < line).is_some() {}
            let addition = added.peek().is_some_and(|range| range.contains_line(line));
            let (text, ending) = LineEnding::split(raw);
            let original = before.get(old_number - 1).copied().unwrap_or(raw);
            let base_ending =
                (!addition && original.len() != raw.len()).then(|| LineEnding::split(original).1);
            result.push(DiffLine {
                base_line: (!addition).then_some(old_number),
                base_bytes: (base_bytes && !addition && !text.is_empty()).then_some(ByteRange {
                    start: base_offset,
                    end: base_offset + text.len(),
                }),
                head_line: Some(line),
                head_bytes: (!text.is_empty()).then_some(ByteRange {
                    start: offset,
                    end: offset + text.len(),
                }),
                text: text.into(),
                ending,
                base_ending,
                syntax: Vec::new(),
                inline: None,
            });
            offset += raw.len();
            if !addition {
                base_offset += original.len();
                old_number += 1;
            }
        }
        result
    }

    fn push(&mut self, line: DiffLine) {
        self.aligned_crlf_lines += usize::from(line.base_ending.is_some());
        self.added_line_count += usize::from(line.base_line.is_none());
        self.deleted_line_count += usize::from(line.head_line.is_none());
        if line.is_change() && !self.lines.last().is_some_and(DiffLine::is_change) {
            self.changes.push(self.lines.len());
        }
        let columns: usize = line
            .text
            .chars()
            .map(|ch| if ch == '\t' { 4 } else { 1 })
            .sum();
        self.max_columns = self.max_columns.max(columns);
        self.lines.push(line);
    }

    /// Changed lines plus up to `radius` unchanged lines on each side.
    #[must_use]
    pub fn context_mask(&self, radius: usize) -> Vec<bool> {
        let mut visible = vec![false; self.lines.len()];
        let mut through = 0;
        for (i, line) in self.lines.iter().enumerate() {
            if line.is_change() {
                let start = through.max(i.saturating_sub(radius));
                through = i
                    .saturating_add(radius)
                    .saturating_add(1)
                    .min(visible.len());
                visible[start..through].fill(true);
            }
        }
        visible
    }

    pub(crate) fn into_rows(
        self,
        context: Option<usize>,
        split: bool,
    ) -> (Vec<DiffLine>, Option<Vec<DiffRow>>) {
        // Align before filtering. Otherwise disconnected runs could become
        // neighbors when their entire separating context is omitted.
        let mut pairs = split.then(|| DiffRow::align(&self.lines));
        let Some(radius) = context else {
            return (self.lines, pairs);
        };
        let visible = self.context_mask(radius);
        if let Some(rows) = &mut pairs {
            let mut index = 0;
            let remap = visible
                .iter()
                .map(|&keep| {
                    keep.then(|| {
                        index += 1;
                        index - 1
                    })
                })
                .collect::<Vec<_>>();
            rows.retain_mut(|row| {
                row.base_index = row.base_index.and_then(|i| remap[i]);
                row.head_index = row.head_index.and_then(|i| remap[i]);
                row.base_index.is_some() || row.head_index.is_some()
            });
        }
        let lines = self
            .lines
            .into_iter()
            .zip(visible)
            .filter_map(|(line, keep)| keep.then_some(line))
            .collect();
        (lines, pairs)
    }
}
