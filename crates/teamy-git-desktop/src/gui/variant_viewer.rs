use super::MethodPicker;
use super::SourceNavigator;
use super::source_rows::SourceRows;
use crate::document::SourceDiff;
use crate::domain::ClassDisplay;
use crate::domain::DiffSettings;
use crate::domain::DiffSide;
use crate::domain::SourceTarget;
use crate::operations::LoadedVariants;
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
    pub class: Option<Box<ClassDisplay>>,
    pub methods: Option<MethodPicker>,
}

impl VariantViewer {
    pub fn new(loaded: LoadedVariants, settings: DiffSettings) -> Self {
        let LoadedVariants {
            summary: info,
            diff,
            class,
        } = loaded;
        let rows = SourceRows::build(&diff, settings);
        let cursor = SourceNavigator::at(diff.changes.first().copied(), None, None);
        Self {
            info,
            diff,
            rows,
            cursor,
            notice: None,
            class,
            methods: None,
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
            class_selection: self.class.as_ref().map(|c| c.selection.clone()),
            class_truncated: self.class.as_ref().is_some_and(|c| c.truncated),
            method_picker: self
                .methods
                .as_ref()
                .zip(self.class.as_ref())
                .map(|(picker, class)| Box::new(picker.snapshot(class))),
        }
    }

    pub fn navigate(&mut self, action: &Action) -> eyre::Result<()> {
        match *action {
            Action::Methods { ref query } => {
                let class = self
                    .class
                    .as_deref()
                    .ok_or_else(|| eyre::eyre!("Compare two JAR class versions first."))?;
                eyre::ensure!(
                    !class.methods.is_empty(),
                    "No changed methods between these versions."
                );
                eyre::ensure!(
                    query.chars().count() <= MethodPicker::LIMIT,
                    "Method query too long."
                );
                self.methods = Some(MethodPicker::new(class, query.clone()));
            }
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
