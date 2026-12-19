use crate::domain::ByteRange;
use crate::domain::ChangedFile;
use crate::domain::DiffLine;
use crate::domain::LineEnding;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SourceDiff {
    pub base_text_unavailable: bool,
    pub lines: Vec<DiffLine>,
    /// Zero-based row indices of the start of each contiguous change.
    pub changes: Vec<usize>,
    pub max_columns: usize,
}

impl SourceDiff {
    pub(crate) fn head_only(head: &str) -> Self {
        let mut result = Self {
            base_text_unavailable: true,
            ..Self::default()
        };
        let mut offset = 0;
        for (i, raw) in head.split_inclusive('\n').enumerate() {
            let (text, ending) = LineEnding::split(raw);
            result.push(DiffLine {
                base_line: None,
                head_line: Some(i + 1),
                head_bytes: (!text.is_empty()).then_some(ByteRange {
                    start: offset,
                    end: offset + text.len(),
                }),
                text: text.into(),
                ending,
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
        let mut result = Self::default();
        let mut removed = file.deletions.iter().peekable();
        let mut added = file.added_lines.iter().peekable();
        let mut offset = 0;
        let mut old_number = 1;
        let before: Vec<_> = base.split_inclusive('\n').collect();
        let mut after = head.split_inclusive('\n');
        for anchor in 0.. {
            while let Some(deletion) = removed.next_if(|d| d.head_anchor_line == anchor) {
                for n in deletion.base_lines.start_line..=deletion.base_lines.end_line {
                    let (text, ending) = LineEnding::split(before[n - 1]);
                    result.push(DiffLine {
                        base_line: Some(n),
                        head_line: None,
                        head_bytes: None,
                        text: text.into(),
                        ending,
                        syntax: Vec::new(),
                        inline: None,
                    });
                    old_number += 1;
                }
            }
            let Some(raw) = after.next() else { break };
            let line = anchor + 1;
            while added.next_if(|range| range.end_line < line).is_some() {}
            let addition = added.peek().is_some_and(|range| range.contains_line(line));
            let (text, ending) = LineEnding::split(raw);
            result.push(DiffLine {
                base_line: (!addition).then_some(old_number),
                head_line: Some(line),
                head_bytes: (!text.is_empty()).then_some(ByteRange {
                    start: offset,
                    end: offset + text.len(),
                }),
                text: text.into(),
                ending,
                syntax: Vec::new(),
                inline: None,
            });
            offset += raw.len();
            if !addition {
                old_number += 1;
            }
        }
        result
    }

    fn push(&mut self, line: DiffLine) {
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

    pub(crate) fn into_lines(self, context: Option<usize>) -> Vec<DiffLine> {
        let Some(radius) = context else {
            return self.lines;
        };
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
        self.lines
            .into_iter()
            .zip(visible)
            .filter_map(|(line, keep)| keep.then_some(line))
            .collect()
    }
}
