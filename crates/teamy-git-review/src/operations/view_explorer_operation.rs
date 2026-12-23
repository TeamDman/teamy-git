use super::FileTree;
use super::FilesListOperation;
use super::OperationError;
use super::SessionShowReport;
use super::TreeRow;
use super::ViewExplorerRequest;
use super::ViewShowReport;
use crate::domain::ExplorerAction as Action;
use crate::domain::ExplorerAnchor;
use crate::domain::ExplorerLayout;
use crate::domain::ExplorerScroll;
use crate::domain::Revision;
use crate::store::SessionStore;
use crate::store::StoreError;
use crate::store::StoredView;

#[derive(Debug)]
pub struct ViewExplorerOperation;

impl ViewExplorerOperation {
    /// Change the explorer using pinned paths. No blob contents are needed.
    /// # Errors
    /// Rejects missing folders, view conflicts and unavailable comparisons.
    pub fn execute(
        store: &SessionStore,
        request: &ViewExplorerRequest,
    ) -> Result<ViewShowReport, OperationError> {
        let session = store.load_session(&request.session_id)?;
        let tree = match request.action {
            Action::Expand(_)
            | Action::Collapse(_)
            | Action::ExpandAll
            | Action::RevealPath(_)
            | Action::Scroll(_) => {
                let (_, files) = FilesListOperation::changes(&session)?;
                FileTree::build(
                    files
                        .iter()
                        .map(|f| TreeRow::file(&f.path, f.change_kind))
                        .collect(),
                )
            }
            _ => FileTree::default(),
        };
        Self::save(store, request, session.revision, &tree)
    }

    /// Reuse the tree of the open comparison after verifying the pins.
    /// # Errors
    /// Rejects stale comparisons, unknown folders and view conflicts.
    pub fn apply_listed(
        store: &SessionStore,
        request: &ViewExplorerRequest,
        loaded: &SessionShowReport,
        tree: &FileTree,
    ) -> Result<ViewShowReport, OperationError> {
        let session = store.load_session(&request.session_id)?;
        if session.session_id != loaded.session_id
            || session.source != loaded.source
            || session.comparison != loaded.comparison
        {
            return Err(OperationError::invalid(
                "Reload the changed comparison before editing the explorer.",
            ));
        }
        Self::save(store, request, session.revision, tree)
    }

    fn save(
        store: &SessionStore,
        request: &ViewExplorerRequest,
        revision: Revision,
        tree: &FileTree,
    ) -> Result<ViewShowReport, OperationError> {
        let (view, ()) = store.mutate_view(
            &request.session_id,
            &request.view_id,
            request.expected_revision,
            |view| Self::apply(view, tree, &request.action),
        )?;
        Ok(ViewShowReport::saved(revision, view))
    }

    fn apply(view: &mut StoredView, tree: &FileTree, action: &Action) -> Result<(), StoreError> {
        match action {
            Action::Visibility(visible) => {
                view.explorer_visible = *visible;
                return Ok(());
            }
            Action::Layout(layout) => {
                if *layout != view.explorer_layout {
                    view.explorer_anchor = None;
                }
                view.explorer_layout = *layout;
                view.explorer_visible = true;
                return Ok(());
            }
            Action::Sort(sort) => {
                if view.explorer_sort != *sort {
                    view.explorer_anchor = None;
                }
                view.explorer_sort = *sort;
                return Ok(());
            }
            Action::HoverPreview(enabled) => {
                view.explorer_hover_preview = *enabled;
                return Ok(());
            }
            Action::Scroll(scroll) => {
                return Self::scroll(view, tree, scroll);
            }
            Action::RevealPath(path) => {
                if !tree.order(None).any(|(file, _)| file == path) {
                    return Err(StoreError::NotFound {
                        entity: "changed file".into(),
                        id: path.to_string(),
                    });
                }
                view.expanded_dirs.extend(path.parent_dirs());
                view.expanded_dirs.sort();
                view.expanded_dirs.dedup();
                view.explorer_anchor = Some(ExplorerAnchor {
                    path: path.clone(),
                    folder: false,
                });
            }
            Action::Expand(path) | Action::Collapse(path) => {
                let directory = tree.directory(path).ok_or_else(|| StoreError::NotFound {
                    entity: "changed folder".into(),
                    id: path.to_string(),
                })?;
                if matches!(action, Action::Expand(_)) {
                    view.expanded_dirs.extend(directory.parent_dirs());
                    view.expanded_dirs.push(directory.clone());
                    view.expanded_dirs.sort();
                    view.expanded_dirs.dedup();
                } else {
                    view.expanded_dirs.retain(|dir| !dir.at_or_below(path));
                    if view.explorer_anchor.as_ref().is_some_and(|anchor| {
                        anchor.path != *directory && anchor.path.at_or_below(directory)
                    }) {
                        view.explorer_anchor = Some(ExplorerAnchor {
                            path: directory.clone(),
                            folder: true,
                        });
                    }
                }
            }
            Action::ExpandAll => view.expanded_dirs = tree.directories(),
            Action::CollapseAll => {
                view.expanded_dirs.clear();
                view.explorer_anchor = None;
            }
            Action::Reveal => {
                if view.selected_file.is_none() {
                    return Err(StoreError::Validation {
                        detail: "Select a file to reveal in the explorer.".into(),
                    });
                }
                view.reveal_selection();
            }
        }
        view.explorer_visible = true;
        view.explorer_layout = ExplorerLayout::Tree;
        Ok(())
    }

    fn scroll(
        view: &mut StoredView,
        tree: &FileTree,
        scroll: &ExplorerScroll,
    ) -> Result<(), StoreError> {
        if !view.explorer_visible {
            return Err(StoreError::Validation {
                detail: "Show the Explorer before scrolling.".into(),
            });
        }
        let expanded =
            (view.explorer_layout == ExplorerLayout::Tree).then_some(view.expanded_dirs.as_slice());
        let rows = tree.sorted_visible(expanded, view.explorer_sort, expanded.is_none());
        let target = scroll.resolve(rows.iter().map(|row| (&row.path, row.is_folder())), view.explorer_anchor.as_ref())
            .ok_or_else(|| StoreError::Validation {
                detail: "No matching Explorer row. Check the current layout and expand its parents or use --reveal-path.".into()
            })?;
        view.explorer_anchor = Some(target);
        Ok(())
    }
}
