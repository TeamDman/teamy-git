use super::SourceDiff;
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
            change: current.and_then(|i| self.change_at(i)),
            change_count: self.changes.len(),
        }
    }
}
