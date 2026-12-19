use super::SourceDiff;
use crate::domain::DiffSide;
use crate::domain::SourcePosition;
use crate::domain::SourceTarget;

impl SourceDiff {
    /// # Errors
    /// Returns an error when the selected side, line or change is unavailable.
    pub fn resolve(&self, target: SourceTarget, current: Option<usize>) -> eyre::Result<usize> {
        let starts = &self.changes;
        let missing = || eyre::eyre!("this file has no text changes");
        match target {
            SourceTarget::Head(n) => self
                .lines
                .iter()
                .position(|l| l.head_line == Some(n))
                .ok_or_else(|| eyre::eyre!("head line {n} is unavailable in this file")),
            SourceTarget::Base(n) => self
                .lines
                .iter()
                .position(|l| l.base_line == Some(n))
                .ok_or_else(|| eyre::eyre!("base line {n} is unavailable in this file")),
            SourceTarget::Column { side, line, column } => {
                let row = self.resolve(SourceTarget::line(side, line, None), current)?;
                let limit = self.lines[row].text.chars().count() + 1;
                eyre::ensure!(
                    (1..=limit).contains(&column),
                    "column {column} is unavailable on line {line} (valid columns 1 to {limit})"
                );
                Ok(row)
            }
            SourceTarget::Change(n) => n
                .checked_sub(1)
                .and_then(|i| starts.get(i))
                .copied()
                .ok_or_else(|| eyre::eyre!("change {n} is unavailable ({} changes)", starts.len())),
            SourceTarget::Next => {
                let index = current.map_or(0, |row| starts.partition_point(|start| *start <= row));
                starts
                    .get(index)
                    .or_else(|| starts.first())
                    .copied()
                    .ok_or_else(missing)
            }
            SourceTarget::Previous => {
                let bound = current
                    .and_then(|row| self.change_at(row).map(|n| starts[n - 1]))
                    .or(current);
                let end = bound.map_or(starts.len(), |row| {
                    starts.partition_point(|start| *start < row)
                });
                starts[..end]
                    .last()
                    .or_else(|| starts.last())
                    .copied()
                    .ok_or_else(missing)
            }
        }
    }

    fn change_at(&self, row: usize) -> Option<usize> {
        self.lines
            .get(row)
            .filter(|line| line.is_change())
            .map(|_| self.changes.partition_point(|start| *start <= row))
    }

    #[must_use]
    pub fn position(&self, current: Option<usize>) -> SourcePosition {
        let line = current.and_then(|i| self.lines.get(i));
        SourcePosition {
            head_line: line.and_then(|l| l.head_line),
            base_line: line.and_then(|l| l.base_line),
            side: line.map(|l| {
                if l.head_line.is_some() {
                    DiffSide::Head
                } else {
                    DiffSide::Base
                }
            }),
            column: None,
            change: current.and_then(|i| self.change_at(i)),
            change_count: self.changes.len(),
            aligned_crlf_lines: self.aligned_crlf_lines,
            added_line_count: self.added_line_count,
            deleted_line_count: self.deleted_line_count,
        }
    }
}

#[test]
fn a_column_counts_characters_including_the_end_of_a_line() {
    let diff = SourceDiff::head_only("π\t🦀x\n\n");
    let resolve = |line, column| {
        diff.resolve(
            SourceTarget::Column {
                side: DiffSide::Head,
                line,
                column,
            },
            None,
        )
    };
    assert_eq!(resolve(1, 1).unwrap(), 0);
    assert_eq!(resolve(1, 5).unwrap(), 0);
    assert_eq!(resolve(2, 1).unwrap(), 1);
    for (line, column) in [(2, 2), (1, 0), (1, 6), (1, usize::MAX)] {
        let error = resolve(line, column).unwrap_err();
        assert!(error.to_string().contains("valid columns"));
    }
}
