use super::ReviewWindowState;
use crate::domain::ExplorerAction;
use crate::domain::ExplorerAnchor;
use crate::domain::ExplorerFocus;
use crate::domain::ExplorerRowAction as Action;
use crate::domain::Revision;
use crate::operations::OperationError;
use crate::operations::TreeEntry;

/// A transient keyboard cursor. Moving it never opens or parks a tab.
#[derive(Debug, Default)]
pub(super) struct ExplorerCursor {
    pub row: Option<ExplorerAnchor>,
    pub request_focus: bool,
    pub reveal: bool,
    pub page: usize,
}

impl ExplorerCursor {
    pub fn clear(&mut self) {
        self.row = None;
        self.request_focus = false;
        self.reveal = false;
    }

    fn choose(&mut self, row: ExplorerAnchor) {
        self.row = Some(row);
        self.reveal = true;
        self.request_focus = true;
    }
}

impl ReviewWindowState {
    pub(super) fn focus_explorer(
        &mut self,
        focus: ExplorerFocus,
        revision: Revision,
    ) -> Result<(), OperationError> {
        self.require_view(revision)?;
        if focus == ExplorerFocus::Action(Action::Clear) {
            self.cursor.clear();
            return Ok(());
        }
        let len = if self.show_tree() {
            self.tree_rows.len()
        } else {
            self.matching_files.len()
        };
        let Some(last) = len.checked_sub(1) else {
            return Err(invalid("No Explorer rows match the current filter."));
        };
        let current = || {
            self.view
                .selected_file
                .as_ref()
                .and_then(|path| {
                    self.explorer_index(&ExplorerAnchor {
                        path: path.clone(),
                        folder: false,
                    })
                })
                .unwrap_or(0)
        };
        let index = match focus {
            ExplorerFocus::Row(row) => self.explorer_index(&row).ok_or_else(|| {
                invalid("No such Explorer row. Check the filter and layout or use --reveal-path.")
            })?,
            ExplorerFocus::Action(Action::Current) => current(),
            ExplorerFocus::Action(action) => {
                let focused = self
                    .cursor
                    .row
                    .as_ref()
                    .and_then(|row| self.explorer_index(row));
                if focused.is_none()
                    && matches!(action, Action::Open | Action::Left | Action::Right)
                {
                    return Err(invalid("Focus a file or folder first."));
                }
                let index = focused.unwrap_or_else(current);
                let page = self.cursor.page.max(1);
                match action {
                    Action::First => 0,
                    Action::Last => last,
                    Action::Previous => index.saturating_sub(1),
                    Action::Next => (index + 1).min(last),
                    Action::PageUp => index.saturating_sub(page),
                    Action::PageDown => index.saturating_add(page).min(last),
                    Action::Open | Action::Left | Action::Right => {
                        self.follow_row(index, action)?
                    }
                    Action::Current | Action::Clear => index,
                }
            }
        };
        let row = self
            .explorer_row(index)
            .ok_or_else(|| invalid("The Explorer changed. Read the rows again."))?;
        if !self.view.explorer_visible {
            self.set_explorer_visible(true, Some(revision))?;
        }
        self.cursor.choose(row);
        Ok(())
    }

    pub(super) fn explorer_row(&self, index: usize) -> Option<ExplorerAnchor> {
        if self.show_tree() {
            let row = self.tree_rows.get(index)?;
            Some(ExplorerAnchor {
                path: row.path.clone(),
                folder: row.is_folder(),
            })
        } else {
            let file = self.files.get(*self.matching_files.get(index)?)?;
            Some(ExplorerAnchor {
                path: file.path.clone(),
                folder: false,
            })
        }
    }

    fn follow_row(&mut self, index: usize, action: Action) -> Result<usize, OperationError> {
        if self.show_tree() {
            let row = &self.tree_rows[index];
            let expanded = matches!(row.entry, TreeEntry::Folder { expanded: true });
            if action == Action::Left && !expanded {
                return Ok(self.tree_rows[..index]
                    .iter()
                    .rposition(|parent| parent.depth < row.depth)
                    .unwrap_or(index));
            }
            if action == Action::Right && expanded {
                return Ok((index + 1).min(self.tree_rows.len() - 1));
            }
            if row.is_folder() {
                let folder = if expanded {
                    ExplorerAction::Collapse(row.path.clone())
                } else {
                    ExplorerAction::Expand(row.path.clone())
                };
                self.configure_explorer(folder, self.view.view_revision)?;
                return Ok(index);
            }
        }
        if action == Action::Open
            && let Some(row) = self.explorer_row(index)
            && self.view.selected_file.as_ref() != Some(&row.path)
        {
            self.select_file(row.path, Some(self.view.view_revision))?;
        }
        Ok(index)
    }
}

fn invalid(message: &str) -> OperationError {
    OperationError::InvalidInput {
        detail: message.into(),
    }
}
