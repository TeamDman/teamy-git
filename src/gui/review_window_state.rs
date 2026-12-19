use super::DraftEditorState;
use crate::document::ReviewDocument;
use crate::domain::DraftId;
use crate::domain::DraftStaleness;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewAnchor;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use crate::domain::WindowId;
use crate::git_review::GitReviewReader;
use crate::git_review::LoadedBlobContent;
use crate::operations::ChangedFileReport;
use crate::operations::DraftCreateOperation;
use crate::operations::DraftCreateRequest;
use crate::operations::DraftDeleteOperation;
use crate::operations::DraftDeleteRequest;
use crate::operations::DraftDetail;
use crate::operations::DraftGetOperation;
use crate::operations::DraftGetRequest;
use crate::operations::DraftUpdateOperation;
use crate::operations::DraftUpdateRequest;
use crate::operations::FilesListOperation;
use crate::operations::FilesListRequest;
use crate::operations::OperationError;
use crate::operations::SessionShowOperation;
use crate::operations::SessionShowReport;
use crate::operations::SessionShowRequest;
use crate::operations::ViewSelectFileOperation;
use crate::operations::ViewSelectFileRequest;
use crate::operations::ViewSetExplorerOperation;
use crate::operations::ViewSetExplorerRequest;
use crate::operations::ViewSetRenderModeOperation;
use crate::operations::ViewSetRenderModeRequest;
use crate::operations::ViewShowOperation;
use crate::operations::ViewShowReport;
use crate::operations::ViewShowRequest;
use crate::store::SessionStore;
use crate::store::StoreError;
use crate::window_ipc::LiveWindowSnapshot;
use crate::window_ipc::WindowRpcErrorKind;
use crate::window_ipc::WindowRpcRequest;
use crate::window_ipc::WindowRpcResponse;
use std::path::Path;
use std::process;

#[derive(Debug)]
pub struct ReviewWindowState {
    pub store: SessionStore,
    pub window_id: WindowId,
    pub session: SessionShowReport,
    pub view: ViewShowReport,
    pub files: Vec<ChangedFileReport>,
    pub document: Option<ReviewDocument>,
    pub active_selection: Option<ReviewAnchor>,
    pub selection_error: Option<String>,
    pub editor: DraftEditorState,
    pub jump_to_draft_id: Option<DraftId>,
    pub viewport_width_px: u32,
    pub viewport_height_px: u32,
    pub pixels_per_point: f32,
    // A watcher refresh may advance the displayed session during an edit.
    edit_revision: Option<Revision>,
}

impl ReviewWindowState {
    /// # Errors
    /// Returns session, view and pinned comparison read failures.
    pub fn load(
        store: SessionStore,
        window_id: WindowId,
        session_id: SessionId,
        view_id: ViewId,
    ) -> eyre::Result<Self> {
        let view = ViewShowOperation::execute(
            &store,
            ViewShowRequest {
                session_id: session_id.clone(),
                view_id,
            },
        )?;
        let session = SessionShowOperation::execute(
            &store,
            SessionShowRequest {
                session_id: session_id.clone(),
            },
        )?;
        let files = FilesListOperation::execute(&store, FilesListRequest { session_id })?.files;
        let document = Self::read_document(&session, &view)?;
        Ok(Self {
            store,
            window_id,
            session,
            view,
            files,
            document,
            active_selection: None,
            selection_error: None,
            editor: DraftEditorState::default(),
            jump_to_draft_id: None,
            viewport_width_px: 0,
            viewport_height_px: 0,
            pixels_per_point: 1.0,
            edit_revision: None,
        })
    }

    fn read_document(
        session: &SessionShowReport,
        view: &ViewShowReport,
    ) -> Result<Option<ReviewDocument>, OperationError> {
        let Some(path) = &view.selected_file else {
            return Ok(None);
        };
        let reader = GitReviewReader::open(Path::new(&session.source.repo_path))?;
        let Some(file) = reader
            .list_changed_files(&session.comparison)?
            .into_iter()
            .find(|file| file.path == *path)
        else {
            return Ok(None);
        };
        let mode = view.render_mode;
        Ok(Some(match reader.load_head_content(&file)? {
            LoadedBlobContent::Utf8Text { blob_id, text } => ReviewDocument::from_utf8(
                file.path,
                file.old_path,
                blob_id,
                text,
                &file.added_lines,
                &file.deletions,
                mode,
            ),
            LoadedBlobContent::NonAnchorable {
                blob_id,
                reason,
                byte_len,
            } => ReviewDocument::non_anchorable(
                file.path,
                file.old_path,
                blob_id,
                reason,
                byte_len,
                mode,
            ),
        }))
    }

    /// # Errors
    /// Propagates read errors without discarding local edits.
    pub fn reload_from_store(&mut self) -> eyre::Result<()> {
        let view = ViewShowOperation::execute(
            &self.store,
            ViewShowRequest {
                session_id: self.session.session_id.clone(),
                view_id: self.view.view_id.clone(),
            },
        )?;
        if view.session_revision != self.session.session_revision {
            self.refresh_session()?;
        }
        self.apply_view(view)?;
        Ok(())
    }

    fn refresh_session(&mut self) -> Result<(), OperationError> {
        let session_id = self.session.session_id.clone();
        let session = SessionShowOperation::execute(
            &self.store,
            SessionShowRequest {
                session_id: session_id.clone(),
            },
        )?;
        if session.comparison != self.session.comparison {
            let files =
                FilesListOperation::execute(&self.store, FilesListRequest { session_id })?.files;
            let document = Self::read_document(&session, &self.view)?;
            self.files = files;
            self.replace_document(document);
        }
        if self.editor.dirty {
            self.edit_revision
                .get_or_insert(self.session.session_revision);
        } else if let Some(id) = self.editor.draft_id.clone() {
            if session.drafts.iter().any(|d| d.draft_id == id) {
                self.editor.load_existing(self.detail(id)?);
            } else {
                self.editor.clear();
            }
        } else if session.comparison != self.session.comparison {
            self.editor.clear();
        }
        self.view.session_revision = session.session_revision;
        self.session = session;
        Ok(())
    }
    fn replace_document(&mut self, doc: Option<ReviewDocument>) {
        self.document = doc;
        self.active_selection = None;
        self.selection_error = None;
        self.jump_to_draft_id = None;
    }
    fn apply_view(&mut self, view: ViewShowReport) -> Result<LiveWindowSnapshot, OperationError> {
        if view.selected_file != self.view.selected_file
            || view.render_mode != self.view.render_mode
        {
            self.replace_document(Self::read_document(&self.session, &view)?);
        }
        self.view = view;
        Ok(self.snapshot())
    }
    #[must_use]
    pub fn snapshot(&self) -> LiveWindowSnapshot {
        LiveWindowSnapshot {
            window_id: self.window_id.clone(),
            pid: process::id(),
            session_id: self.session.session_id.clone(),
            view_id: self.view.view_id.clone(),
            session_revision: self.session.session_revision,
            view_revision: self.view.view_revision,
            provenance: StateProvenance::Live {
                window_id: self.window_id.to_string(),
            },
            explorer_visible: self.view.explorer_visible,
            selected_file: self.view.selected_file.clone(),
            open_tabs: self.view.open_tabs.clone(),
            render_mode: self.view.render_mode,
            viewport_width_px: self.viewport_width_px,
            viewport_height_px: self.viewport_height_px,
            pixels_per_point: self.pixels_per_point,
            dirty_draft_editor: self.editor.dirty,
        }
    }
    /// # Errors
    /// Propagates operation conflicts and document read failures.
    pub fn select_file(
        &mut self,
        path: RepoRelativePath,
        expected_view_revision: Option<Revision>,
    ) -> Result<LiveWindowSnapshot, OperationError> {
        let view = ViewSelectFileOperation::execute(
            &self.store,
            ViewSelectFileRequest {
                session_id: self.session.session_id.clone(),
                view_id: self.view.view_id.clone(),
                path,
                expected_revision: expected_view_revision.unwrap_or(self.view.view_revision),
            },
        )?;
        self.apply_view(view)
    }
    /// # Errors
    /// Propagates operation conflicts and document read failures.
    pub fn set_explorer_visible(
        &mut self,
        visible: bool,
        expected_view_revision: Option<Revision>,
    ) -> Result<LiveWindowSnapshot, OperationError> {
        let view = ViewSetExplorerOperation::execute(
            &self.store,
            ViewSetExplorerRequest {
                session_id: self.session.session_id.clone(),
                view_id: self.view.view_id.clone(),
                visible,
                expected_revision: expected_view_revision.unwrap_or(self.view.view_revision),
            },
        )?;
        self.apply_view(view)
    }
    /// # Errors
    /// Propagates operation conflicts and document read failures.
    pub fn set_render_mode(
        &mut self,
        mode: RenderMode,
        expected_view_revision: Option<Revision>,
    ) -> Result<LiveWindowSnapshot, OperationError> {
        let view = ViewSetRenderModeOperation::execute(
            &self.store,
            ViewSetRenderModeRequest {
                session_id: self.session.session_id.clone(),
                view_id: self.view.view_id.clone(),
                render_mode: mode,
                expected_revision: expected_view_revision.unwrap_or(self.view.view_revision),
            },
        )?;
        self.apply_view(view)
    }
    pub fn step_changed_file(&mut self, forward: bool) {
        let len = self.files.len();
        if len == 0 {
            return;
        }
        let current = self
            .files
            .iter()
            .position(|f| Some(&f.path) == self.view.selected_file.as_ref());
        let next = if forward {
            current.map_or(0, |i| (i + 1) % len)
        } else {
            current.unwrap_or(0).checked_sub(1).unwrap_or(len - 1)
        };
        if let Err(e) = self.select_file(self.files[next].path.clone(), None) {
            self.selection_error = Some(e.to_string());
        }
    }
    fn detail(&self, draft_id: DraftId) -> Result<DraftDetail, OperationError> {
        DraftGetOperation::execute(
            &self.store,
            DraftGetRequest {
                session_id: self.session.session_id.clone(),
                draft_id,
            },
        )
    }
    /// # Errors
    /// Rejects missing drafts and replacement of unsaved edits.
    pub fn open_draft_in_editor(&mut self, draft_id: DraftId) -> Result<(), OperationError> {
        if self.editor.dirty {
            return Err(OperationError::InvalidInput {
                detail: "Save or discard your edit first.".into(),
            });
        }
        let detail = self.detail(draft_id)?;
        if detail.staleness == DraftStaleness::Fresh {
            if Some(&detail.anchor.path) != self.view.selected_file.as_ref() {
                self.select_file(detail.anchor.path.clone(), None)?;
            }
            self.jump_to_draft_id = Some(detail.draft_id.clone());
        }
        self.edit_revision = None;
        self.editor.load_existing(detail);
        Ok(())
    }
    pub(super) fn discard(&mut self) {
        self.editor.clear();
        self.edit_revision = None;
    }
    pub(super) fn reload_editor(&mut self) -> eyre::Result<()> {
        self.reload_from_store()?;
        let latest = self
            .editor
            .draft_id
            .clone()
            .filter(|id| self.session.drafts.iter().any(|d| &d.draft_id == id))
            .map(|id| self.detail(id))
            .transpose()?;
        self.discard();
        if let Some(detail) = latest {
            self.editor.load_existing(detail);
        }
        Ok(())
    }
    fn write_draft(&self) -> Result<DraftId, OperationError> {
        let session_id = self.session.session_id.clone();
        let expected_revision = self.edit_revision.unwrap_or(self.session.session_revision);
        let body = self.editor.body.clone();
        if let Some(draft_id) = self.editor.draft_id.clone() {
            return Ok(DraftUpdateOperation::execute(
                &self.store,
                DraftUpdateRequest {
                    session_id,
                    draft_id,
                    body,
                    expected_revision,
                },
            )?
            .draft
            .draft_id);
        }
        let anchor =
            self.editor
                .pending_anchor
                .as_ref()
                .ok_or_else(|| OperationError::InvalidInput {
                    detail: "Select a passage first.".into(),
                })?;
        Ok(DraftCreateOperation::execute(
            &self.store,
            DraftCreateRequest {
                session_id,
                path: anchor.path.clone(),
                blob_id: anchor.blob_id.clone(),
                byte_range: anchor.byte_range,
                rendered_quote: Some(anchor.rendered_quote.clone()),
                body,
                expected_revision,
            },
        )?
        .draft
        .draft_id)
    }
    fn record_error(&mut self, error: &OperationError) {
        if let OperationError::Store(StoreError::RevisionConflict {
            expected, actual, ..
        }) = error
        {
            self.editor.mark_conflict(*expected, *actual);
        } else {
            self.editor.notice = Some(error.to_string());
        }
    }
    /// # Errors
    /// Preserves edits on validation or revision failure.
    pub fn save_draft(&mut self) -> Result<(), OperationError> {
        let id = self.write_draft().inspect_err(|e| self.record_error(e))?;
        self.editor.draft_id = Some(id);
        self.editor.dirty = false;
        self.edit_revision = None;
        self.refresh_session()?;
        self.editor.notice = Some("Saved locally".into());
        Ok(())
    }
    /// # Errors
    /// Returns revision, deletion or refresh failures.
    pub fn delete_draft(&mut self, draft_id: DraftId) -> Result<(), OperationError> {
        let selected = self.editor.draft_id.as_ref() == Some(&draft_id);
        DraftDeleteOperation::execute(
            &self.store,
            DraftDeleteRequest {
                session_id: self.session.session_id.clone(),
                draft_id,
                expected_revision: self.edit_revision.unwrap_or(self.session.session_revision),
            },
        )
        .inspect_err(|e| self.record_error(e))?;
        if selected {
            self.discard();
        }
        self.refresh_session()
    }
    pub fn handle_ipc_request(&mut self, request: WindowRpcRequest) -> Option<WindowRpcResponse> {
        let result = match request {
            WindowRpcRequest::Capture => return None,
            WindowRpcRequest::Show => Ok(self.snapshot()),
            WindowRpcRequest::SelectFile {
                path,
                expected_view_revision,
            } => self.select_file(path, Some(expected_view_revision)),
            WindowRpcRequest::SetExplorerVisible {
                visible,
                expected_view_revision,
            } => self.set_explorer_visible(visible, Some(expected_view_revision)),
            WindowRpcRequest::SetRenderMode {
                render_mode,
                expected_view_revision,
            } => self.set_render_mode(render_mode, Some(expected_view_revision)),
        };
        Some(result.map_or_else(|e| Self::rpc_error(&e), WindowRpcResponse::Snapshot))
    }
    fn rpc_error(e: &OperationError) -> WindowRpcResponse {
        let (kind, expected_revision, actual_revision) = match e {
            OperationError::Store(StoreError::RevisionConflict {
                expected, actual, ..
            }) => (
                WindowRpcErrorKind::RevisionConflict,
                Some(expected.value()),
                Some(actual.value()),
            ),
            OperationError::NotFound { .. }
            | OperationError::Store(StoreError::NotFound { .. }) => {
                (WindowRpcErrorKind::NotFound, None, None)
            }
            OperationError::InvalidInput { .. }
            | OperationError::Anchor(_)
            | OperationError::Store(StoreError::Validation { .. }) => {
                (WindowRpcErrorKind::InvalidInput, None, None)
            }
            _ => (WindowRpcErrorKind::Internal, None, None),
        };
        WindowRpcResponse::Error {
            kind,
            message: e.to_string(),
            expected_revision,
            actual_revision,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::GitObjectId;
    use crate::operations::ReviewOpenOperation;
    use crate::operations::ReviewOpenRequest;
    use crate::paths::AppHome;
    use std::fs;
    use std::process::Command;
    use tempfile::TempDir;
    fn fixture() -> (TempDir, ReviewWindowState) {
        let dir = TempDir::new().unwrap();
        let repo = dir.path().join("repo");
        fs::create_dir(&repo).unwrap();
        let git = |args: &[&str]| {
            let out = Command::new("git")
                .current_dir(&repo)
                .args([
                    "-c",
                    "user.name=Review",
                    "-c",
                    "user.email=test@example.invalid",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(args)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8(out.stdout).unwrap().trim().to_owned()
        };
        git(&["init", "-q"]);
        git(&["commit", "--allow-empty", "-qm", "base"]);
        let base = GitObjectId::parse(git(&["rev-parse", "HEAD"])).unwrap();
        for name in ["a.md", "b.md"] {
            fs::write(repo.join(name), "Passage\n").unwrap();
        }
        git(&["add", "."]);
        git(&["commit", "-qm", "head"]);
        let head = GitObjectId::parse(git(&["rev-parse", "HEAD"])).unwrap();
        let store = SessionStore::new(AppHome(dir.path().join("home")));
        let opened = ReviewOpenOperation::execute(
            &store,
            ReviewOpenRequest {
                repo_path: repo,
                base,
                head,
                merge_base: None,
                remote_url: None,
                pr_number: None,
                session_id: None,
                view_id: None,
            },
        )
        .unwrap();
        let state = ReviewWindowState::load(
            store,
            WindowId::generate().unwrap(),
            opened.session_id,
            opened.view_id,
        )
        .unwrap();
        (dir, state)
    }
    #[test]
    fn dirty_reload_conflict_and_explicit_reload() {
        let (_dir, mut state) = fixture();
        let anchor = state
            .document
            .as_ref()
            .unwrap()
            .build_anchor(
                state.session.source.clone(),
                state.session.comparison.clone(),
                0,
                0..4,
            )
            .unwrap();
        state.editor.start_new(anchor);
        state.editor.body = "first".into();
        state.save_draft().unwrap();
        let id = state.editor.draft_id.clone().unwrap();
        state.discard();
        state.open_draft_in_editor(id.clone()).unwrap();
        state.editor.body = "private unsaved text".into();
        state.editor.dirty = true;
        DraftUpdateOperation::execute(
            &state.store,
            DraftUpdateRequest {
                session_id: state.session.session_id.clone(),
                draft_id: id.clone(),
                body: "external".into(),
                expected_revision: state.session.session_revision,
            },
        )
        .unwrap();
        state.reload_from_store().unwrap();
        assert_eq!(state.session.session_revision.value(), 3);
        assert_eq!(state.editor.body, "private unsaved text");
        assert!(matches!(
            state.save_draft(),
            Err(OperationError::Store(StoreError::RevisionConflict { .. }))
        ));
        state.reload_from_store().unwrap();
        assert!(
            state.snapshot().dirty_draft_editor
                && state.editor.is_conflict
                && state.editor.notice.is_some()
        );
        assert_eq!(state.editor.body, "private unsaved text");
        assert!(!format!("{:?}", state.editor).contains("private unsaved text"));
        state.reload_editor().unwrap();
        assert_eq!(state.editor.body, "external");
        assert!(!state.editor.dirty && !state.editor.is_conflict);
        state.delete_draft(id).unwrap();
        assert_eq!(state.session.drafts, []);
    }
    #[test]
    fn ipc_and_file_steps_share_view_revisions() {
        let (_dir, mut state) = fixture();
        let hide = WindowRpcRequest::SetExplorerVisible {
            visible: false,
            expected_view_revision: Revision::INITIAL,
        };
        let Some(WindowRpcResponse::Snapshot(live)) = state.handle_ipc_request(hide.clone()) else {
            panic!("missing snapshot")
        };
        let stored = state
            .store
            .load_view(&live.session_id, &live.view_id)
            .unwrap();
        assert_eq!(stored.revision, live.view_revision);
        assert!(!stored.explorer_visible && !live.explorer_visible);
        assert!(matches!(
            state.handle_ipc_request(hide),
            Some(WindowRpcResponse::Error {
                kind: WindowRpcErrorKind::RevisionConflict,
                expected_revision: Some(1),
                actual_revision: Some(2),
                ..
            })
        ));
        for (forward, index) in [(false, 1), (true, 0), (true, 1)] {
            state.step_changed_file(forward);
            assert_eq!(
                state.document.as_ref().unwrap().path,
                state.files[index].path
            );
            assert_eq!(
                state
                    .store
                    .load_view(&live.session_id, &live.view_id)
                    .unwrap()
                    .selected_file,
                state.view.selected_file
            );
        }
        assert!(
            state
                .handle_ipc_request(WindowRpcRequest::Capture)
                .is_none()
        );
    }
}
