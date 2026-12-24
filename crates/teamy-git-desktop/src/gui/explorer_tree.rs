use super::ReviewWindowState;
use crate::domain::ExplorerAction as Action;
use crate::domain::ExplorerAnchor;
use crate::domain::ExplorerLayout;
use crate::domain::ExplorerScroll;
use crate::domain::FileFilter;
use crate::domain::Revision;
use crate::operations::FileTree;
use crate::operations::OperationError;
use crate::operations::ViewExplorerOperation;
use crate::operations::ViewExplorerRequest;

impl ReviewWindowState {
    /// Searching temporarily shows flat matches. Every matching file is
    /// reachable without changing the user's saved expansion.
    pub(super) fn show_tree(&self) -> bool {
        self.view.explorer_layout == ExplorerLayout::Tree && self.file_filter.is_empty()
    }

    pub(super) fn reset_tree(&mut self) {
        self.tree = None;
        self.refresh_tree();
    }

    pub(super) fn refresh_tree(&mut self) {
        if self.view.explorer_layout == ExplorerLayout::Tree {
            let index = self.tree.get_or_insert_with(|| FileTree::new(&self.files));
            self.tree_rows = index.sorted_visible(
                Some(&self.view.expanded_dirs),
                self.view.explorer_sort,
                false,
            );
        } else {
            self.tree_rows.clear();
        }
    }

    pub(super) fn configure_explorer(
        &mut self,
        action: Action,
        expected_revision: Revision,
    ) -> Result<(), OperationError> {
        let reveal = matches!(action, Action::Reveal | Action::RevealPath(_));
        let to_top = matches!(action, Action::CollapseAll);
        let explicit = reveal || matches!(action, Action::Scroll(_));
        let action = if let Action::Scroll(scroll) = action {
            self.require_view(expected_revision)?;
            let destination = self.scroll_destination(&scroll)?;
            if !self.file_filter.is_empty() {
                // Filters are temporary. Do not replace the user's unfiltered
                // position with a match under a possibly collapsed branch.
                self.explorer_target = Some(destination);
                return Ok(());
            }
            Action::Scroll(ExplorerScroll::To(destination))
        } else {
            action
        };
        let tree = self.tree.get_or_insert_with(|| FileTree::new(&self.files));
        let view = ViewExplorerOperation::apply_listed(
            &self.store,
            &ViewExplorerRequest {
                session_id: self.session.session_id.clone(),
                view_id: self.view.view_id.clone(),
                expected_revision,
                action,
            },
            &self.session,
            tree,
        )?;
        self.apply_view(view)?;
        if reveal && !self.file_filter.is_empty() {
            self.file_filter = FileFilter::default();
            self.rebuild_matches();
        }
        if explicit {
            self.explorer_target.clone_from(&self.view.explorer_anchor);
        }
        self.reveal_tree |= reveal || to_top;
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn take_explorer_target(&mut self) -> Option<usize> {
        let anchor = self.explorer_target.take()?;
        self.explorer_index(&anchor)
    }

    pub(super) fn explorer_index(&self, anchor: &ExplorerAnchor) -> Option<usize> {
        if self.show_tree() {
            self.tree_rows
                .iter()
                .position(|row| anchor.matches(&row.path, row.is_folder()))
        } else {
            self.matching_files
                .iter()
                .position(|&i| self.files[i].path == anchor.path)
                .filter(|_| !anchor.folder)
        }
    }

    fn scroll_destination(
        &self,
        scroll: &ExplorerScroll,
    ) -> Result<ExplorerAnchor, OperationError> {
        if !self.view.explorer_visible {
            return Err(OperationError::InvalidInput {
                detail: "Show the Explorer before scrolling.".into(),
            });
        }
        let first = self.explorer_first.unwrap_or_default();
        let from = self.explorer_row(first);
        let target = if self.show_tree() {
            scroll.resolve(
                self.tree_rows
                    .iter()
                    .map(|row| (&row.path, row.is_folder())),
                from.as_ref(),
            )
        } else {
            scroll.resolve(
                self.matching_files
                    .iter()
                    .map(|&i| (&self.files[i].path, false)),
                from.as_ref(),
            )
        };
        target.ok_or_else(|| OperationError::InvalidInput {
            detail: "No matching Explorer row. Check the filter and layout or use --reveal-path."
                .into(),
        })
    }
}
