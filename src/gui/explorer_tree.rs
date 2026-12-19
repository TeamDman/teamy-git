use super::ReviewWindowState;
use crate::domain::ExplorerAction as Action;
use crate::domain::ExplorerLayout;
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
            self.tree_rows = index.visible(Some(&self.view.expanded_dirs));
        } else {
            self.tree_rows.clear();
        }
    }

    pub(super) fn configure_explorer(
        &mut self,
        action: Action,
        expected_revision: Revision,
    ) -> Result<(), OperationError> {
        let reveal = matches!(action, Action::Reveal);
        let to_top = matches!(action, Action::CollapseAll);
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
        self.reveal_tree |= reveal || to_top;
        Ok(())
    }
}
