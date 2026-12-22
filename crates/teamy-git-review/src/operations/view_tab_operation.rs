use super::OperationError;
use super::ViewSelectFileOperation;
use super::ViewSelectFileRequest;
use super::ViewShowReport;
use super::ViewTabRequest;
use crate::domain::TabAction;
use crate::store::SessionStore;
use crate::store::StoreError;
use crate::store::StoredView;

#[derive(Debug)]
pub struct ViewTabOperation;

impl ViewTabOperation {
    /// # Errors
    /// Fails if the named tab is not open, the view changed or the store is unavailable.
    pub fn execute(
        store: &SessionStore,
        request: &ViewTabRequest,
    ) -> Result<ViewShowReport, OperationError> {
        if let TabAction::Preview(path) = &request.action {
            return ViewSelectFileOperation::preview(
                store,
                ViewSelectFileRequest {
                    session_id: request.session_id.clone(),
                    view_id: request.view_id.clone(),
                    path: path.clone(),
                    expected_revision: request.expected_revision,
                },
            );
        }
        let session = store.load_session(&request.session_id)?;
        let (view, ()) = store.mutate_view(
            &request.session_id,
            &request.view_id,
            request.expected_revision,
            |view| Self::apply(view, &request.action),
        )?;
        Ok(ViewShowReport::saved(session.revision, view))
    }

    fn apply(view: &mut StoredView, action: &TabAction) -> Result<(), StoreError> {
        let tabs = &mut view.open_tabs;
        let target = match action {
            TabAction::Close(Some(path))
            | TabAction::CloseOthers(Some(path))
            | TabAction::Keep(Some(path)) => Some(path),
            _ => view.selected_file.as_ref(),
        }
        .ok_or_else(|| StoreError::Validation {
            detail: "no file tabs are open".into(),
        })?;
        let index = tabs
            .iter()
            .position(|p| p == target)
            .ok_or_else(|| StoreError::NotFound {
                entity: "open tab".into(),
                id: target.to_string(),
            })?;
        let next = match action {
            TabAction::Preview(_) => {
                return Err(StoreError::Validation {
                    detail: "preview requires a validated changed file".into(),
                });
            }
            TabAction::Keep(_) => {
                if view.preview_tab.as_ref() == Some(target) {
                    view.preview_tab = None;
                }
                return Ok(());
            }
            TabAction::Next => Some(tabs[(index + 1) % tabs.len()].clone()),
            TabAction::Previous => Some(tabs[(index + tabs.len() - 1) % tabs.len()].clone()),
            TabAction::Close(_) => {
                let removed = tabs.remove(index);
                if view.preview_tab.as_ref() == Some(&removed) {
                    view.preview_tab = None;
                }
                if view.selected_file.as_ref() != Some(&removed) {
                    return Ok(());
                }
                tabs.get(index).or_else(|| tabs.last()).cloned()
            }
            TabAction::CloseOthers(_) => {
                let keep = tabs[index].clone();
                tabs.retain(|p| *p == keep);
                view.preview_tab = None;
                Some(keep)
            }
            TabAction::CloseAll => {
                tabs.clear();
                view.preview_tab = None;
                None
            }
        };
        if view.selected_file != next {
            view.scroll_anchor = None;
            view.selected_file = next;
            view.reveal_selection();
        }
        Ok(())
    }
}
