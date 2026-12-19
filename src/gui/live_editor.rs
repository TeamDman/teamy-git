use super::ReviewWindowState;
use crate::domain::Revision;
use crate::operations::OperationError as Error;
use crate::store::StoreError;
use crate::window_ipc::EditorAction;

impl ReviewWindowState {
    fn can_begin_edit(&self, expected: Revision) -> Result<(), Error> {
        if self.editor.dirty {
            return Err(Error::InvalidInput {
                detail: "Save or discard your edit first.".into(),
            });
        }
        let session_id = &self.session.session_id;
        for actual in [
            self.session.session_revision,
            self.store.load_session(session_id)?.revision,
        ] {
            if actual != expected {
                return Err(StoreError::RevisionConflict {
                    entity: "session".into(),
                    id: session_id.to_string(),
                    expected,
                    actual,
                }
                .into());
            }
        }
        Ok(())
    }

    pub(super) fn check_edit(&self, edit: u64) -> Result<(), Error> {
        if self.editor.revision != Some(edit) {
            return Err(Error::InvalidInput {
                detail: "The editor changed or closed. Check window show before retrying.".into(),
            });
        }
        Ok(())
    }

    pub(super) fn apply_editor_action(&mut self, action: EditorAction) -> Result<(), Error> {
        let body = match action {
            EditorAction::Comment {
                path,
                blob_id,
                byte_range,
                expected_session_revision,
                body,
            } => {
                self.can_begin_edit(expected_session_revision)?;
                let doc = self
                    .document
                    .as_ref()
                    .filter(|d| d.path == path && d.blob_id.as_ref() == Some(&blob_id))
                    .ok_or_else(|| Error::InvalidInput {
                        detail: "Choose the selected file and its pinned head blob.".into(),
                    })?;
                let anchor = doc.build_anchor_from_byte_range(
                    self.session.source.clone(),
                    self.session.comparison.clone(),
                    byte_range,
                )?;
                if !self.view.drafts_visible {
                    self.set_drafts_visible(true, None)?;
                }
                self.edit_revision = None;
                self.editor.start_new(anchor);
                body
            }
            EditorAction::Edit {
                draft_id,
                expected_session_revision,
                body,
            } => {
                self.can_begin_edit(expected_session_revision)?;
                self.open_draft_in_editor(draft_id)?;
                if !self.view.drafts_visible {
                    self.set_drafts_visible(true, None)?;
                }
                body
            }
            EditorAction::Discard { edit } => {
                self.check_edit(edit)?;
                self.discard();
                return Ok(());
            }
            EditorAction::Reload { edit } => {
                self.check_edit(edit)?;
                return self.reload_editor().map_err(|e| Error::InvalidInput {
                    detail: e.to_string(),
                });
            }
            EditorAction::Save { edit } => {
                self.check_edit(edit)?;
                if !self.editor.dirty {
                    return Err(Error::InvalidInput {
                        detail: "No unsaved draft edits.".into(),
                    });
                }
                return self.save_draft();
            }
        };
        if let Some(body) = body {
            self.editor.body = body;
            self.editor.changed();
        }
        Ok(())
    }
}
