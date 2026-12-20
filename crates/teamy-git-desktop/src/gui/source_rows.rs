use super::display_row::DisplayRow;
use super::wrapped_rows::WrappedRows;
use crate::document::SourceDiff;
use crate::domain::DiffLayout;
use crate::domain::DiffRow;
use crate::domain::DiffSettings;

/// Cache just the layout. Default unified mode uses the source indices
/// directly and allocates no per-row storage.
#[derive(Debug, Default)]
pub(super) struct SourceRows {
    pub settings: DiffSettings,
    pub wrapped: WrappedRows,
    pub hidden: usize,
    pub line_counts: [usize; 2],
    total: usize,
    positions: Vec<usize>,
    rows: Vec<DisplayRow>,
}

impl SourceRows {
    pub fn build(diff: &SourceDiff, settings: DiffSettings) -> Self {
        let mut result = Self {
            settings,
            total: diff.lines.len(),
            ..Self::default()
        };
        // Equal Java, aligned line endings and mode-only changes can all
        // produce an entirely unchanged document. Positive context must
        // leave something to read. An explicit changes-only view still folds.
        let context = settings
            .context
            .filter(|&n| n == 0 || !diff.changes.is_empty());
        if settings.layout == DiffLayout::Unified && context.is_none() {
            return result;
        }
        if settings.layout == DiffLayout::Split {
            result.line_counts = [
                diff.lines
                    .iter()
                    .rev()
                    .find_map(|l| l.base_line)
                    .unwrap_or(0),
                diff.lines
                    .iter()
                    .rev()
                    .find_map(|l| l.head_line)
                    .unwrap_or(0),
            ];
        }
        let mask = context.map(|n| diff.context_mask(n));
        let mut append = |row: DisplayRow| {
            if let Some(i) = row.source()
                && mask.as_ref().is_some_and(|shown| !shown[i])
            {
                if let Some(DisplayRow::Gap { end, .. }) = result.rows.last_mut()
                    && *end == i
                {
                    *end += 1;
                } else {
                    result.rows.push(DisplayRow::Gap {
                        start: i,
                        end: i + 1,
                    });
                }
                result.hidden += 1;
            } else {
                result.rows.push(row);
            }
        };
        match settings.layout {
            DiffLayout::Unified => {
                for i in 0..result.total {
                    append(DisplayRow::Unified(i));
                }
            }
            DiffLayout::Split => {
                for pair in DiffRow::align(&diff.lines) {
                    append(DisplayRow::Split(pair));
                }
            }
        }
        result.positions.resize(result.total, 0);
        result.reindex();
        result
    }

    fn reindex(&mut self) {
        for (pos, &row) in self.rows.iter().enumerate() {
            match row {
                DisplayRow::Unified(i) => self.positions[i] = pos,
                DisplayRow::Split(pair) => {
                    if let Some(i) = pair.base_index {
                        self.positions[i] = pos;
                    }
                    if let Some(i) = pair.head_index {
                        self.positions[i] = pos;
                    }
                }
                DisplayRow::Gap { start, end } => self.positions[start..end].fill(pos),
            }
        }
    }

    pub fn len(&self) -> usize {
        if self.positions.is_empty() {
            self.total
        } else {
            self.rows.len()
        }
    }

    pub fn row(&self, position: usize) -> DisplayRow {
        if self.positions.is_empty() {
            DisplayRow::Unified(position)
        } else {
            self.rows[position]
        }
    }

    pub fn position(&self, index: usize) -> usize {
        self.positions.get(index).copied().unwrap_or(index)
    }

    /// Navigation into hidden context opens a small neighborhood around
    /// the target. Clicking a gap or expanding by line opens that whole run.
    pub fn reveal(&mut self, index: usize) {
        let Some(radius) = self.settings.context else {
            return;
        };
        let pos = self.position(index);
        if let Some(&DisplayRow::Gap { start, end }) = self.rows.get(pos) {
            let first = index.saturating_sub(radius).max(start);
            let last = index.saturating_add(radius).saturating_add(1).min(end);
            self.expand(pos, start, end, first, last);
        }
    }

    pub fn expand_at(&mut self, index: usize) -> bool {
        let pos = self.position(index);
        let Some(&DisplayRow::Gap { start, end }) = self.rows.get(pos) else {
            return false;
        };
        self.expand(pos, start, end, start, end);
        true
    }

    fn expand(&mut self, pos: usize, start: usize, end: usize, first: usize, last: usize) {
        let layout = self.settings.layout;
        let before = (first > start).then_some(DisplayRow::Gap { start, end: first });
        let after = (end > last).then_some(DisplayRow::Gap { start: last, end });
        let context = (first..last).map(|i| match layout {
            DiffLayout::Unified => DisplayRow::Unified(i),
            DiffLayout::Split => DisplayRow::Split(DiffRow {
                base_index: Some(i),
                head_index: Some(i),
            }),
        });
        self.rows
            .splice(pos..=pos, before.into_iter().chain(context).chain(after));
        self.hidden -= last - first;
        self.wrapped = WrappedRows::default();
        self.reindex();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::DiffLine;
    use crate::domain::LineEnding;

    fn source() -> SourceDiff {
        let mut diff = SourceDiff::default();
        for n in 1..=40 {
            let mut line = DiffLine {
                base_line: Some(n),
                head_line: Some(n),
                base_bytes: None,
                head_bytes: None,
                text: n.to_string(),
                ending: LineEnding::Lf,
                base_ending: None,
                syntax: Vec::new(),
                inline: None,
            };
            if n == 3 {
                diff.changes.push(diff.lines.len());
                let mut removed = line.clone();
                removed.head_line = None;
                diff.lines.push(removed);
                line.base_line = None;
            }
            diff.lines.push(line);
        }
        diff
    }

    #[test]
    fn matching_text_stays_readable_unless_changes_only_was_requested() {
        let mut diff = source();
        diff.lines.retain(|line| !line.is_change());
        diff.changes.clear();
        for layout in [DiffLayout::Unified, DiffLayout::Split] {
            let view = |context| {
                SourceRows::build(
                    &diff,
                    DiffSettings {
                        layout,
                        context,
                        ..DiffSettings::default()
                    },
                )
            };
            let visible = view(Some(5));
            assert_eq!(visible.len(), diff.lines.len());
            assert_eq!(visible.hidden, 0);
            assert_eq!(visible.row(0).source(), Some(0));
            let mut folded = view(Some(0));
            assert_eq!(folded.hidden, diff.lines.len());
            assert_eq!(folded.len(), 1);
            assert!(folded.expand_at(0));
            assert_eq!(folded.len(), visible.len());
        }
    }

    #[test]
    fn jumping_and_expanding_keep_both_sides_in_sync() {
        let diff = source();
        for layout in [DiffLayout::Unified, DiffLayout::Split] {
            let mut display = SourceRows::build(
                &diff,
                DiffSettings {
                    layout,
                    context: Some(1),
                    ..DiffSettings::default()
                },
            );
            let paired = layout == DiffLayout::Split;
            assert_eq!(display.hidden, 37);
            assert_eq!(display.len(), if paired { 5 } else { 6 });
            assert_eq!(display.position(2) == display.position(3), paired);
            assert_eq!(display.row(display.position(12)).source(), None);
            display.reveal(12);
            assert_eq!(display.hidden, 34);
            for i in 11..=13 {
                assert_eq!(display.row(display.position(i)).source(), Some(i));
            }
            assert!(!display.expand_at(12));
            assert!(display.expand_at(9));
            assert!(display.expand_at(0));
            assert!(display.expand_at(40));
            assert_eq!(display.hidden, 0);
            let original = SourceRows::build(
                &diff,
                DiffSettings {
                    layout,
                    context: None,
                    ..DiffSettings::default()
                },
            );
            assert_eq!(display.len(), original.len());
            for i in 0..display.len() {
                assert_eq!(display.row(i), original.row(i));
            }
        }
    }
}
