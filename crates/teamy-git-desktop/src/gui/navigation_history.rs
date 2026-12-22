use super::NavigationPoint;
use super::ReviewWindowState;
use super::SourceNavigator;
use crate::domain::ClassView;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::operations::OperationError;
use crate::operations::ViewShowReport;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::collections::VecDeque;

#[derive(Debug, Default)]
pub(super) struct NavigationHistory {
    pub back: VecDeque<NavigationPoint>,
    pub forward: VecDeque<NavigationPoint>,
    /// Only inactive open tabs in the current comparison. Closing a tab
    /// releases its location without changing the Back and Forward stacks.
    tabs: BTreeMap<RepoRelativePath, NavigationPoint>,
}

impl NavigationHistory {
    const LIMIT: usize = 100;

    fn push(stack: &mut VecDeque<NavigationPoint>, point: NavigationPoint) {
        if stack.len() == Self::LIMIT {
            stack.pop_front();
        }
        stack.push_back(point);
    }

    pub fn remember(&mut self, from: Option<NavigationPoint>) {
        if let Some(point) = from {
            Self::push(&mut self.back, point);
        }
        self.forward.clear();
    }

    pub fn switch_tab(
        &mut self,
        from: Option<NavigationPoint>,
        previous: &ViewShowReport,
        view: &ViewShowReport,
    ) -> Option<NavigationPoint> {
        if let Some(point) = from {
            self.tabs.insert(point.path.clone(), point);
        }
        if !view.open_tabs.starts_with(&previous.open_tabs) {
            let retained: BTreeSet<_> = view.open_tabs.iter().collect();
            self.tabs.retain(|path, _| retained.contains(path));
        }
        self.tabs.remove(view.selected_file.as_ref()?)
    }

    fn stack(&mut self, forward: bool) -> &mut VecDeque<NavigationPoint> {
        if forward {
            &mut self.forward
        } else {
            &mut self.back
        }
    }
}

impl ReviewWindowState {
    pub(super) fn location(&self) -> Option<NavigationPoint> {
        Some(NavigationPoint {
            path: self.view.selected_file.clone()?,
            mode: self.view.render_mode,
            class: self
                .document
                .as_ref()
                .and_then(|doc| doc.class.as_ref())
                .map(|c| c.selection.clone()),
            row: self.navigator.row,
            target: self
                .document
                .as_ref()
                .and_then(|doc| self.navigator.target(doc.source_diff.as_ref()?)),
            side: self.navigator.side,
            diff: self.view.diff,
            column: self.navigator.column,
            offset: self.navigator.offset,
            size: self.navigator.last_size,
            wrapped_target_visible: self.navigator.wrapped_target_visible,
            wrapped_top: self.navigator.wrapped_top,
            markdown: self.markdown_position,
        })
    }

    pub(super) fn navigate(
        &mut self,
        forward: bool,
        revision: Revision,
    ) -> Result<(), OperationError> {
        let destination = self.history.stack(forward).back().cloned().ok_or_else(|| {
            OperationError::InvalidInput {
                detail: if forward {
                    "No forward location."
                } else {
                    "No previous location."
                }
                .into(),
            }
        })?;
        let from = self.location();
        let next = self.select_view_with_intent(
            destination.path.clone(),
            revision,
            Some(destination.mode),
            true,
        )?;
        // Back and Forward move entries between stacks only after a successful
        // view change. A rejected revision must leave both directions intact.
        self.replace_view(next)?;
        self.history.stack(forward).pop_back();
        if let Some(point) = from {
            NavigationHistory::push(self.history.stack(!forward), point);
        }
        self.restore_location(&destination);
        Ok(())
    }

    pub(super) fn restore_location(&mut self, destination: &NavigationPoint) {
        // Raw offsets, listing rows and rows in one method are different coordinates.
        if destination
            .class
            .as_ref()
            .is_some_and(|c| c.view == ClassView::Source)
            && self.cached_java().is_none()
        {
            // History never starts a provider. After a different class took
            // the single cache slot, use the default listing and its own cursor.
            return;
        }
        if let Some(selection) = &destination.class
            && self
                .document
                .as_ref()
                .and_then(|doc| doc.class.as_ref())
                .is_none_or(|c| &c.selection != selection)
            && let Err(error) = self.select_class(selection)
        {
            self.selection_error = Some(error.to_string());
            return;
        }
        if let Some(diff) = self
            .document
            .as_ref()
            .and_then(|doc| doc.source_diff.as_ref())
        {
            let row = if self.view.diff.eol == destination.diff.eol {
                destination.row
            } else {
                destination
                    .target
                    .and_then(|target| diff.resolve(target, None).ok())
            };
            if let Some(row) = row {
                self.source_rows.reveal(row);
            }
            let offset = if self.view.diff == destination.diff && destination.diff.context.is_none()
            {
                destination.offset
            } else {
                None
            };
            self.navigator = SourceNavigator::at(row, row.and(destination.column), offset);
            self.navigator.side = row.and(destination.side);
            if offset.is_some() {
                self.navigator.last_size = destination.size;
                self.navigator.wrapped_target_visible = destination.wrapped_target_visible;
                self.navigator.wrapped_top = destination.wrapped_top;
            }
        }
        if self.markdown().is_some() {
            self.markdown_position = destination.markdown;
            self.markdown_position.restore = true;
        }
        self.active_selection = None;
        self.selection_error = None;
    }
}
