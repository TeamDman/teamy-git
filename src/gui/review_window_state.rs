use super::DraftEditorState;
use super::DraftGroups;
use super::DraftPreview;
use super::FindBar;
use super::MarkdownPosition;
use super::NavigationHistory;
use super::SourceNavigator;
use super::source_rows::SourceRows;
use crate::document::DocumentContentState;
use crate::document::ReviewDocument;
use crate::domain::DraftId;
use crate::domain::DraftStaleness;
use crate::domain::FileFilter;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewAnchor;
use crate::domain::ReviewStatus;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::SourceTarget;
use crate::domain::TabAction;
use crate::domain::ViewId;
use crate::git_review::GitReviewReader;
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
use crate::operations::FileTree;
use crate::operations::FilesDiffOperation;
use crate::operations::FilesListOperation;
use crate::operations::FilesListRequest;
use crate::operations::OperationError;
use crate::operations::SessionShowReport;
use crate::operations::TreeRow;
use crate::operations::ViewSelectFileOperation;
use crate::operations::ViewSelectFileRequest;
use crate::operations::ViewSetDraftsOperation;
use crate::operations::ViewSetDraftsRequest;
use crate::operations::ViewSetExplorerOperation;
use crate::operations::ViewSetExplorerRequest;
use crate::operations::ViewSetRenderModeOperation;
use crate::operations::ViewSetRenderModeRequest;
use crate::operations::ViewShowOperation;
use crate::operations::ViewShowReport;
use crate::operations::ViewShowRequest;
use crate::operations::ViewTabOperation;
use crate::operations::ViewTabRequest;
use crate::store::SessionStore;
use crate::store::StoreError;
use crate::window_ipc::ReviewAction;
use crate::window_ipc::ReviewIdentity;
use crate::window_ipc::WindowRpcErrorKind;
use crate::window_ipc::WindowRpcResponse;
use std::path::Path;

#[derive(Debug)]
pub struct ReviewWindowState {
    pub store: SessionStore,
    pub session: SessionShowReport,
    pub view: ViewShowReport,
    pub files: Vec<ChangedFileReport>,
    pub(super) tree: Option<FileTree>,
    pub(super) tree_rows: Vec<TreeRow>,
    pub(super) reveal_tree: bool,
    pub(super) file_filter: FileFilter,
    pub(super) matching_files: Vec<usize>,
    pub document: Option<ReviewDocument>,
    pub(super) source_rows: SourceRows,
    pub(super) history: NavigationHistory,
    pub(super) navigator: SourceNavigator,
    pub(super) markdown_position: MarkdownPosition,
    pub(super) find_bar: Option<FindBar>,
    pub active_selection: Option<ReviewAnchor>,
    pub selection_error: Option<String>,
    pub editor: DraftEditorState,
    pub(super) draft_groups: DraftGroups,
    pub jump_to_draft_id: Option<DraftId>,
    // A watcher refresh may advance the displayed session during an edit.
    pub(super) edit_revision: Option<Revision>,
}

impl ReviewWindowState {
    /// # Errors
    /// Returns session, view and pinned comparison read failures.
    pub fn load(store: SessionStore, session_id: SessionId, view_id: ViewId) -> eyre::Result<Self> {
        let view = ViewShowOperation::execute(
            &store,
            ViewShowRequest {
                session_id: session_id.clone(),
                view_id,
            },
        )?;
        let (session, draft_groups) = DraftPreview::read(&store, session_id.clone())?;
        let files = FilesListOperation::execute(&store, FilesListRequest { session_id })?.files;
        let document = Self::read_document(&session, &view, &files)?;
        let mut state = Self {
            tree: None,
            source_rows: SourceRows::default(),
            tree_rows: Vec::new(),
            reveal_tree: true,
            store,
            session,
            view,
            file_filter: FileFilter::default(),
            matching_files: (0..files.len()).collect(),
            files,
            document,
            history: NavigationHistory::default(),
            navigator: SourceNavigator::default(),
            markdown_position: MarkdownPosition::default(),
            find_bar: None,
            active_selection: None,
            selection_error: None,
            editor: DraftEditorState::default(),
            draft_groups,
            jump_to_draft_id: None,
            edit_revision: None,
        };
        state.refresh_tree();
        state.reset_source_rows();
        Ok(state)
    }

    fn read_document(
        session: &SessionShowReport,
        view: &ViewShowReport,
        files: &[ChangedFileReport],
    ) -> Result<Option<ReviewDocument>, OperationError> {
        let Some(path) = &view.selected_file else {
            return Ok(None);
        };
        let reader = GitReviewReader::open(Path::new(&session.source.repo_path))?;
        let Some(file) = files.iter().find(|file| file.path == *path) else {
            return Ok(None);
        };
        let mut doc = FilesDiffOperation::document(
            &reader,
            file.entry(),
            if path.is_markdown() {
                view.render_mode
            } else {
                RenderMode::PlainSource
            },
            true,
        )?;
        if let Some(diff) = doc.source_diff.as_mut() {
            diff.mark_inline_edits();
        }
        Ok(Some(doc))
    }

    pub(super) fn can_preview_markdown(&self) -> bool {
        self.document.as_ref().is_some_and(|doc| {
            doc.path.is_markdown() && matches!(doc.state, DocumentContentState::Anchorable { .. })
        })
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

    pub(super) fn refresh_session(&mut self) -> Result<(), OperationError> {
        let session_id = self.session.session_id.clone();
        let (session, draft_groups) = DraftPreview::read(&self.store, session_id.clone())?;
        if session.comparison != self.session.comparison {
            let files =
                FilesListOperation::execute(&self.store, FilesListRequest { session_id })?.files;
            let document = Self::read_document(&session, &self.view, &files)?;
            self.history = NavigationHistory::default();
            self.files = files;
            self.rebuild_matches();
            self.reset_tree();
            self.replace_document(document);
        } else if session.reviewed_files != self.session.reviewed_files {
            for file in &mut self.files {
                file.status = ReviewStatus::for_path(&file.path, &session.reviewed_files);
            }
            self.rebuild_matches();
            self.reset_tree();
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
        self.draft_groups = draft_groups;
        self.session = session;
        Ok(())
    }
    fn replace_document(&mut self, doc: Option<ReviewDocument>) {
        self.document = doc;
        self.find_bar = None;
        self.navigator = SourceNavigator::default();
        self.markdown_position = MarkdownPosition::default();
        self.reset_source_rows();
        self.active_selection = None;
        self.selection_error = None;
        self.jump_to_draft_id = None;
    }
    pub(super) fn tab(
        &mut self,
        action: TabAction,
        expected_revision: Revision,
    ) -> Result<(), OperationError> {
        let view = ViewTabOperation::execute(
            &self.store,
            &ViewTabRequest {
                session_id: self.session.session_id.clone(),
                view_id: self.view.view_id.clone(),
                action,
                expected_revision,
            },
        )?;
        self.apply_view(view)
    }
    pub(super) fn apply_view(&mut self, view: ViewShowReport) -> Result<(), OperationError> {
        let changed = self.view.selected_file != view.selected_file;
        let from = changed.then(|| self.location()).flatten();
        self.replace_view(view)?;
        if changed {
            self.history.remember(from);
        }
        Ok(())
    }

    pub(super) fn replace_view(&mut self, view: ViewShowReport) -> Result<(), OperationError> {
        if view.selected_file != self.view.selected_file
            || view.render_mode != self.view.render_mode
        {
            self.replace_document(Self::read_document(&self.session, &view, &self.files)?);
        }
        let rebuild = self.view.expanded_dirs != view.expanded_dirs
            || self.view.explorer_layout != view.explorer_layout;
        self.reveal_tree |= self.view.selected_file != view.selected_file
            || self.view.explorer_layout != view.explorer_layout
            || self.view.explorer_visible != view.explorer_visible;
        let relayout = self.view.diff != view.diff;
        self.view = view;
        if relayout {
            self.reset_source_rows();
            self.navigator.recenter();
        }
        if rebuild {
            self.refresh_tree();
        }
        Ok(())
    }
    #[must_use]
    pub fn identity(&self) -> ReviewIdentity {
        ReviewIdentity {
            session_id: self.session.session_id.clone(),
            view_id: self.view.view_id.clone(),
            session_revision: self.session.session_revision,
            view_revision: self.view.view_revision,
        }
    }
    /// # Errors
    /// Propagates operation conflicts and document read failures.
    pub fn select_file(
        &mut self,
        path: RepoRelativePath,
        expected_view_revision: Option<Revision>,
    ) -> Result<(), OperationError> {
        let view = self.select_view(
            path,
            expected_view_revision.unwrap_or(self.view.view_revision),
            None,
        )?;
        self.apply_view(view)
    }
    /// A jump to another file or into a Markdown preview is a single visit.
    /// Save the requested file and source mode under the same revision check.
    pub(super) fn visit_source(
        &mut self,
        path: RepoRelativePath,
        target: SourceTarget,
        revision: Revision,
    ) -> Result<(), OperationError> {
        let mode = path.is_markdown().then_some(RenderMode::PlainSource);
        let switch = self.view.selected_file.as_ref() != Some(&path)
            || mode.is_some_and(|m| m != self.view.render_mode);
        let from = switch.then(|| self.location()).flatten();
        let view = self.select_view(path, revision, mode)?;
        self.replace_view(view)?;
        self.jump_with_history(target, !switch)?;
        if switch {
            self.history.remember(from);
        }
        Ok(())
    }
    pub(super) fn select_view(
        &self,
        path: RepoRelativePath,
        expected_revision: Revision,
        mode: Option<RenderMode>,
    ) -> Result<ViewShowReport, OperationError> {
        ViewSelectFileOperation::select_listed(
            &self.store,
            ViewSelectFileRequest {
                session_id: self.session.session_id.clone(),
                view_id: self.view.view_id.clone(),
                path,
                expected_revision,
            },
            &self.session,
            &self.files,
            mode,
        )
    }
    /// # Errors
    /// Propagates operation conflicts and document read failures.
    pub fn set_explorer_visible(
        &mut self,
        visible: bool,
        expected_view_revision: Option<Revision>,
    ) -> Result<(), OperationError> {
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
    pub fn set_drafts_visible(
        &mut self,
        visible: bool,
        expected_view_revision: Option<Revision>,
    ) -> Result<(), OperationError> {
        let view = ViewSetDraftsOperation::execute(
            &self.store,
            ViewSetDraftsRequest {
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
    ) -> Result<(), OperationError> {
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
    pub(super) fn rebuild_matches(&mut self) {
        self.matching_files.clear();
        let matches = self.file_filter.predicate();
        self.matching_files
            .extend(self.files.iter().enumerate().filter_map(|(i, f)| {
                matches(&f.path, f.old_path.as_ref(), f.change_kind, f.status).then_some(i)
            }));
    }

    pub(super) fn current_file(&self) -> Option<&ChangedFileReport> {
        let path = self.view.selected_file.as_ref()?;
        self.files
            .binary_search_by(|file| file.path.cmp(path))
            .ok()
            .map(|index| &self.files[index])
    }

    pub(super) fn file_position(&self) -> Option<usize> {
        let path = self.view.selected_file.as_ref()?;
        self.matching_files
            .binary_search_by(|&i| self.files[i].path.cmp(path))
            .ok()
    }

    pub fn step_changed_file(&mut self, forward: bool) {
        if let Err(e) = self.step_file(forward, self.view.view_revision) {
            self.selection_error = Some(e.to_string());
        }
    }

    fn step_file(&mut self, forward: bool, revision: Revision) -> Result<(), OperationError> {
        let len = self.matching_files.len();
        if len == 0 {
            return Err(OperationError::InvalidInput {
                detail: "No files match this filter.".into(),
            });
        }
        let position = self.view.selected_file.as_ref().map_or(Err(0), |path| {
            self.matching_files
                .binary_search_by(|&i| self.files[i].path.cmp(path))
        });
        // A progress filter can hide the selected file immediately after it
        // is marked. Continue from that place in the sorted file list.
        let next = match (forward, position) {
            (true, Ok(i)) => (i + 1) % len,
            (true, Err(i)) => i % len,
            (false, Ok(i) | Err(i)) => i.checked_sub(1).unwrap_or(len - 1),
        };
        let file = &self.files[self.matching_files[next]];
        self.select_file(file.path.clone(), Some(revision))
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
        self.editor.focus = true;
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
    /// # Errors
    /// Reports invalid paths and optimistic concurrency conflicts to the live caller.
    pub fn apply_action(&mut self, request: ReviewAction) -> Result<(), OperationError> {
        match request {
            ReviewAction::Tab {
                action,
                expected_view_revision,
            } => self.tab(action, expected_view_revision),
            ReviewAction::Mark {
                paths,
                status,
                expected_session_revision,
            } => self.mark(paths, status, expected_session_revision),
            ReviewAction::Editor(action) => self.apply_editor_action(action),
            ReviewAction::Step {
                forward,
                expected_view_revision,
            } => self.step_file(forward, expected_view_revision),
            ReviewAction::Navigate {
                forward,
                expected_view_revision,
            } => self.navigate(forward, expected_view_revision),
            ReviewAction::Find(action) => self.find(action),
            ReviewAction::SetDiff {
                update,
                expected_view_revision,
            } => self.set_diff(update, expected_view_revision),
            ReviewAction::ExpandDiff { head_line } => self.expand_diff(head_line),
            ReviewAction::Jump(target) => self.jump(target),
            ReviewAction::Filter(filter) => {
                self.file_filter = filter;
                self.rebuild_matches();
                Ok(())
            }
            ReviewAction::SelectFile {
                path,
                expected_view_revision,
            } => self.select_file(path, Some(expected_view_revision)),
            ReviewAction::Explorer {
                action,
                expected_view_revision,
            } => self.configure_explorer(action, expected_view_revision),
            ReviewAction::SetExplorerVisible {
                visible,
                expected_view_revision,
            } => self.set_explorer_visible(visible, Some(expected_view_revision)),
            ReviewAction::SetDraftsVisible {
                visible,
                expected_view_revision,
            } => self.set_drafts_visible(visible, Some(expected_view_revision)),
            ReviewAction::SetRenderMode {
                render_mode,
                expected_view_revision,
            } => self.set_render_mode(render_mode, Some(expected_view_revision)),
        }
    }
    pub(super) fn rpc_error(e: &OperationError) -> WindowRpcResponse {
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
    use teamy_git_fixtures as fixtures;
    use tempfile::TempDir;
    fn fixture() -> (TempDir, ReviewWindowState) {
        let dir = TempDir::new().unwrap();
        let repo = dir.path().join("repo");
        fs::create_dir(&repo).unwrap();
        fixtures::init(&repo);
        let base = GitObjectId::parse(fixtures::commit(&repo)).unwrap();
        for name in ["a.md", "b.md"] {
            fs::write(repo.join(name), "Passage\n").unwrap();
        }
        let head = GitObjectId::parse(fixtures::commit(&repo)).unwrap();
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
        let state = ReviewWindowState::load(store, opened.session_id, opened.view_id).unwrap();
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
        assert!(state.editor.dirty && state.editor.is_conflict && state.editor.notice.is_some());
        assert_eq!(state.editor.body, "private unsaved text");
        assert!(!format!("{:?}", state.editor).contains("private unsaved text"));
        state.reload_editor().unwrap();
        assert_eq!(state.editor.body, "external");
        assert!(!state.editor.dirty && !state.editor.is_conflict);
        state.delete_draft(id).unwrap();
        assert_eq!(state.session.drafts, []);
    }
    #[test]
    fn stale_change_list_cannot_select_a_file_from_a_previous_comparison() {
        let (_dir, mut state) = fixture();
        let before = state.view.clone();
        let path = state.files[1].path.clone();
        let missing = RepoRelativePath::parse("not-in-review.md").unwrap();
        assert!(matches!(
            state.select_file(missing, None),
            Err(OperationError::NotFound { .. })
        ));
        let session = &state.session;
        state
            .store
            .mutate_session(&session.session_id, session.session_revision, |record| {
                record.comparison.head = record.comparison.base.clone();
                Ok(())
            })
            .unwrap();
        assert!(matches!(
            state.select_file(path, None),
            Err(OperationError::InvalidInput { .. })
        ));
        assert_eq!(state.view, before);
        assert_eq!(
            state
                .store
                .load_view(&before.session_id, &before.view_id)
                .unwrap()
                .revision,
            before.view_revision
        );
    }

    #[test]
    fn ipc_and_file_steps_share_view_revisions() {
        let (_dir, mut state) = fixture();
        let hide = ReviewAction::SetExplorerVisible {
            visible: false,
            expected_view_revision: Revision::INITIAL,
        };
        state.apply_action(hide.clone()).unwrap();
        let live = state.identity();
        let stored = state
            .store
            .load_view(&live.session_id, &live.view_id)
            .unwrap();
        assert_eq!(stored.revision, live.view_revision);
        assert!(!stored.explorer_visible && !state.view.explorer_visible);
        assert!(matches!(
            ReviewWindowState::rpc_error(&state.apply_action(hide).unwrap_err()),
            WindowRpcResponse::Error {
                kind: WindowRpcErrorKind::RevisionConflict,
                expected_revision: Some(1),
                actual_revision: Some(2),
                ..
            }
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
    }
}
