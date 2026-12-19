use super::ReviewWindowState;
use crate::domain::DiffSide;
use crate::domain::RenderMode;
use crate::domain::ReviewAnchor;
use crate::domain::Revision;
use crate::domain::SourceTarget;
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

    /// Resolve the side before returning a live snapshot. A removed Markdown
    /// passage has no rendered counterpart, so show the source beside it.
    pub(super) fn reveal_comment(&mut self, anchor: &ReviewAnchor) -> Result<(), Error> {
        let mode = (anchor.side == DiffSide::Base
            && anchor.path.is_markdown()
            && self.view.render_mode == RenderMode::RenderedMarkdown)
            .then_some(RenderMode::SplitMarkdown);
        if mode.is_some() || Some(&anchor.path) != self.view.selected_file.as_ref() {
            let next = self.select_view(anchor.path.clone(), self.view.view_revision, mode)?;
            self.apply_view(next)?;
        }
        let target = self
            .document
            .as_ref()
            .and_then(|doc| doc.source_diff.as_ref())
            .and_then(|diff| {
                diff.lines.iter().find_map(|line| {
                    let bytes = line.bytes(anchor.side)?;
                    if !bytes.overlaps(&anchor.byte_range) {
                        return None;
                    }
                    let start = anchor.byte_range.start.saturating_sub(bytes.start);
                    let column = line.text.get(..start)?.chars().count() + 1;
                    let number = match anchor.side {
                        DiffSide::Base => line.base_line?,
                        DiffSide::Head => line.head_line?,
                    };
                    Some(SourceTarget::line(anchor.side, number, Some(column)))
                })
            });
        if let Some(target) = target {
            self.jump_with_history(target, false)?;
        } else if anchor.side == DiffSide::Head && self.markdown().is_some() {
            self.markdown_position
                .follow_source(Some(anchor.byte_range.start));
        }
        Ok(())
    }

    pub(super) fn apply_editor_action(&mut self, action: EditorAction) -> Result<(), Error> {
        let body = match action {
            EditorAction::Comment {
                path,
                side,
                blob_id,
                byte_range,
                expected_session_revision,
                body,
            } => {
                self.can_begin_edit(expected_session_revision)?;
                let doc = self
                    .document
                    .as_ref()
                    .filter(|d| d.path == path && d.blob_for(side) == Some(&blob_id))
                    .ok_or_else(|| Error::InvalidInput {
                        detail: match side {
                            DiffSide::Head => "Choose the selected file and its pinned head blob.",
                            DiffSide::Base => {
                                "Choose the selected file and its pinned UTF-8 base blob."
                            }
                        }
                        .into(),
                    })?;
                let anchor = doc.build_source_anchor(
                    self.session.source.clone(),
                    self.session.comparison.clone(),
                    side,
                    byte_range,
                )?;
                if !self.view.drafts_visible {
                    self.set_drafts_visible(true, None)?;
                }
                self.reveal_comment(&anchor)?;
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
