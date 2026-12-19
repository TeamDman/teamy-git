use super::SourceNavigator;
use super::source_rows::SourceRows;
use crate::document::SourceDiff;
use crate::domain::DiffSettings;
use crate::domain::DiffSide;
use crate::domain::SourceTarget;
use crate::operations::VariantSummary;
use crate::window_ipc::VariantAction as Action;
use crate::window_ipc::VariantSnapshot;

#[derive(Debug)]
pub(super) struct VariantViewer {
    pub info: VariantSummary,
    pub diff: SourceDiff,
    pub rows: SourceRows,
    pub cursor: SourceNavigator,
    pub notice: Option<String>,
}

impl VariantViewer {
    pub fn new(info: VariantSummary, diff: SourceDiff, settings: DiffSettings) -> Self {
        let rows = SourceRows::build(&diff, settings);
        let cursor = SourceNavigator::at(diff.changes.first().copied(), None, None);
        Self {
            info,
            diff,
            rows,
            cursor,
            notice: None,
        }
    }

    pub fn snapshot(&self) -> VariantSnapshot {
        let mut position = self.diff.position(self.cursor.row);
        position.column = self.cursor.column;
        position.side = self.cursor.side.or(position.side);
        VariantSnapshot {
            summary: self.info.clone(),
            same_entry: self.info.same_entry(),
            settings: self.rows.settings,
            position,
            hidden_lines: self.rows.hidden,
        }
    }

    pub fn navigate(&mut self, action: &Action) -> eyre::Result<()> {
        match *action {
            Action::Set(update) => {
                update.validate()?;
                let mut settings = self.rows.settings;
                update.apply(&mut settings);
                self.rows = SourceRows::build(&self.diff, settings);
                if let Some(row) = self.cursor.row {
                    self.rows.reveal(row);
                }
                self.cursor.recenter();
            }
            Action::Jump(target) => {
                let row = self.diff.resolve(target, self.cursor.row)?;
                self.cursor = SourceNavigator::at(Some(row), target.column(), None);
                self.cursor.side = match target {
                    SourceTarget::Base(_) => Some(DiffSide::Base),
                    SourceTarget::Column { side, .. } => Some(side),
                    _ => self.diff.position(Some(row)).side,
                };
                self.rows.reveal(row);
            }
            Action::Expand { right_line } => {
                let row = self.diff.resolve(SourceTarget::Head(right_line), None)?;
                eyre::ensure!(
                    self.rows.expand_at(row),
                    "Right line {right_line} is already visible."
                );
            }
            _ => {
                eyre::bail!("Choose a navigation or display action.");
            }
        }
        self.notice = None;
        Ok(())
    }
}
