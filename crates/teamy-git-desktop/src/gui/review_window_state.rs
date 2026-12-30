use super::DraftEditorState;
use super::DraftGroups;
use super::DraftPreview;
use super::ExplorerCursor;
use super::FindBar;
use super::MarkdownPosition;
use super::NavigationHistory;
use super::SourceNavigator;
use super::source_rows::SourceRows;
use super::tab_syntax::TabSyntax;
use crate::document::DocumentContentState;
use crate::document::ReviewDocument;
use crate::domain::ClassSelection;
use crate::domain::DraftId;
use crate::domain::DraftStaleness;
use crate::domain::ExplorerAnchor;
use crate::domain::FileFilter;
use crate::domain::JarCounts;
use crate::domain::LayoutUpdate;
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
use crate::operations::ContentCounts;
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
use crate::operations::JavaClassSource;
use crate::operations::OperationError;
use crate::operations::ReviewSnapshot;
use crate::operations::SessionShowReport;
use crate::operations::TreeRow;
use crate::operations::ViewLayoutOperation;
use crate::operations::ViewLayoutRequest;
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
use std::sync::Arc;

#[derive(Debug)]
pub struct ReviewWindowState {
    pub store: SessionStore,
    pub session: SessionShowReport,
    pub view: ViewShowReport,
    pub files: Vec<ChangedFileReport>,
    pub(super) tree: Option<FileTree>,
    pub(super) tree_rows: Vec<TreeRow>,
    pub(super) reveal_tree: bool,
    pub(super) cursor: ExplorerCursor,
    pub(super) explorer_target: Option<ExplorerAnchor>,
    pub(super) explorer_first: Option<usize>,
    pub(super) file_filter: FileFilter,
    pub(super) matching_files: Vec<usize>,
    pub(super) content_counts: ContentCounts,
    pub(super) jar_counts: Option<JarCounts>,
    pub document: Option<ReviewDocument>,
    pub(super) java_source: Option<Arc<JavaClassSource>>,
    pub(super) source_rows: SourceRows,
    pub(super) tab_syntax: TabSyntax,
    pub(super) history: NavigationHistory,
    pub(super) navigator: SourceNavigator,
    pub(super) markdown_position: MarkdownPosition,
    pub(super) find_bar: Option<FindBar>,
    pub active_selection: Option<ReviewAnchor>,
    pub selection_error: Option<String>,
    pub editor: DraftEditorState,
    pub(super) draft_groups: DraftGroups,
    // A watcher refresh may advance the displayed session during an edit.
    pub(super) edit_revision: Option<Revision>,
}

impl ReviewWindowState {
    pub(super) fn diff_rows(&self) -> Option<&SourceRows> {
        self.document.as_ref()?.source_diff.as_ref()?;
        Some(&self.source_rows)
    }

    /// # Errors
    /// Returns session, view and pinned comparison read failures.
    #[tracing::instrument(name = "load_review_window", level = "info", skip_all)]
    pub fn load(store: SessionStore, session_id: SessionId, view_id: ViewId) -> eyre::Result<Self> {
        let (snapshot, view, files) = ReviewSnapshot::open(
            &store,
            ViewShowRequest {
                session_id,
                view_id,
            },
        )?;
        let draft_groups = DraftPreview::grouped(&snapshot);
        let session = snapshot.session;
        let mut tab_syntax = TabSyntax::default();
        let document = Self::read_document(&session, &view, &files, &mut tab_syntax)?;
        let navigator = SourceNavigator::for_document(document.as_ref());
        let mut state = Self {
            tree: None,
            source_rows: SourceRows::default(),
            tab_syntax,
            tree_rows: Vec::new(),
            reveal_tree: true,
            cursor: ExplorerCursor::default(),
            explorer_target: None,
            explorer_first: None,
            store,
            session,
            view,
            file_filter: FileFilter::default(),
            matching_files: Vec::with_capacity(files.len()),
            content_counts: ContentCounts::default(),
            jar_counts: None,
            files,
            document,
            java_source: None,
            history: NavigationHistory::default(),
            navigator,
            markdown_position: MarkdownPosition::default(),
            find_bar: None,
            active_selection: None,
            selection_error: None,
            editor: DraftEditorState::default(),
            draft_groups,
            edit_revision: None,
        };
        state.rebuild_matches();
        state.refresh_tree();
        state.reset_source_rows();
        Ok(state)
    }

    #[tracing::instrument(
        name = "open_selected_file",
        level = "info",
        skip_all,
        fields(reused_syntax = false)
    )]
    fn read_document(
        session: &SessionShowReport,
        view: &ViewShowReport,
        files: &[ChangedFileReport],
        tab_syntax: &mut TabSyntax,
    ) -> Result<Option<ReviewDocument>, OperationError> {
        let Some(path) = &view.selected_file else {
            return Ok(None);
        };
        let Ok(index) = files.binary_search_by(|file| file.path.cmp(path)) else {
            return Ok(None);
        };
        let reader = GitReviewReader::open_source(&session.source)?;
        let file = &files[index];
        let mut doc = tab_syntax.read(file, view.diff.eol, |syntax| {
            FilesDiffOperation::aligned_document(
                &reader,
                file.entry(),
                if path.is_markdown() {
                    view.render_mode
                } else {
                    RenderMode::PlainSource
                },
                syntax,
                view.diff.eol,
            )
        })?;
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
        self.apply_view(view)?;
        Ok(())
    }

    pub(super) fn refresh_session(&mut self) -> Result<(), OperationError> {
        let (snapshot, changed_files) =
            ReviewSnapshot::refresh(&self.store, &self.session, &self.files)?;
        let session = &snapshot.session;
        let comparison_changed = changed_files.is_some();
        if let Some(files) = changed_files {
            let mut tab_syntax = TabSyntax::default();
            let document = Self::read_document(session, &self.view, &files, &mut tab_syntax)?;
            self.tab_syntax = tab_syntax;
            self.history = NavigationHistory::default();
            self.java_source = None;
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
        } else if let Some(id) = &self.editor.draft_id {
            if let Some(detail) = snapshot.detail(id) {
                self.editor.load_existing(detail);
            } else {
                self.editor.clear();
            }
        } else if comparison_changed {
            self.editor.clear();
        }
        self.view.session_revision = session.session_revision;
        self.draft_groups = DraftPreview::grouped(&snapshot);
        self.session = snapshot.session;
        Ok(())
    }
    pub(super) fn replace_document(&mut self, doc: Option<ReviewDocument>) {
        self.document = doc;
        self.find_bar = None;
        // Center the first changed line for partially modified files and
        // override any egui scroll memory for a previously closed tab.
        self.navigator = SourceNavigator::for_document(self.document.as_ref());
        self.markdown_position = MarkdownPosition::jump(None);
        self.reset_source_rows();
        self.active_selection = None;
        self.selection_error = None;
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
        if view.session_revision != self.session.session_revision {
            self.refresh_session()?;
        }
        let changed = self.view.selected_file != view.selected_file;
        let from = changed.then(|| self.location()).flatten();
        self.replace_view(view)?;
        if changed {
            self.history.remember(from);
        }
        Ok(())
    }

    fn needs_document(&self, view: &ViewShowReport) -> bool {
        view.selected_file != self.view.selected_file
            || (self.document.as_ref().is_none_or(|doc| doc.class.is_none())
                && (view.render_mode != self.view.render_mode
                    || view.diff.eol != self.view.diff.eol))
    }

    pub(super) fn replace_view(&mut self, view: ViewShowReport) -> Result<(), OperationError> {
        let doc = if self.needs_document(&view) {
            Self::read_document(&self.session, &view, &self.files, &mut self.tab_syntax)?
        } else {
            None
        };
        self.install_view(view, doc);
        Ok(())
    }

    fn install_view(&mut self, mut view: ViewShowReport, doc: Option<ReviewDocument>) {
        // A view write can race a session save. Never claim a newer
        // session revision than the data actually loaded by this window.
        view.session_revision = self.session.session_revision;
        let switching = view.selected_file != self.view.selected_file;
        if self.view.open_tabs != view.open_tabs || self.view.diff.eol != view.diff.eol {
            self.tab_syntax.retain(&view);
        }
        let mut destination = None;
        if self.needs_document(&view) {
            if switching {
                destination = self.history.switch_tab(self.location(), &self.view, &view);
                if let Some(previous) = &mut self.document {
                    self.tab_syntax.park(previous, self.view.diff.eol, &view);
                }
            } else if self.view.diff.eol != view.diff.eol {
                destination = self.location();
            }
            self.replace_document(doc);
        }
        if !switching && view.open_tabs != self.view.open_tabs {
            self.history.switch_tab(None, &self.view, &view);
        }
        let sort_changed = self.view.explorer_sort != view.explorer_sort;
        let rebuild = sort_changed
            || self.view.expanded_dirs != view.expanded_dirs
            || self.view.explorer_layout != view.explorer_layout;
        self.reveal_tree |= self.view.selected_file != view.selected_file
            || self.view.explorer_layout != view.explorer_layout
            || self.view.explorer_visible != view.explorer_visible;
        let restore = self.view.explorer_anchor != view.explorer_anchor
            || rebuild
            || switching
            || self.view.explorer_visible != view.explorer_visible;
        if switching || !view.explorer_visible || self.view.explorer_layout != view.explorer_layout
        {
            self.cursor.clear();
        }
        if restore {
            self.explorer_first = None;
            if self.file_filter.is_empty() {
                self.explorer_target.clone_from(&view.explorer_anchor);
            }
        }
        let relayout = self.view.diff != view.diff;
        self.view = view;
        if sort_changed {
            self.rebuild_matches();
        }
        if relayout {
            self.reset_source_rows();
            self.navigator.recenter();
        }
        if let Some(point) = destination {
            self.restore_location(&point);
        }
        if rebuild {
            self.refresh_tree();
        }
    }

    /// Opening Both and jumping to a removed line is one history entry.
    /// Validate the target before writing the saved view and reuse its diff.
    pub(super) fn reveal_source(
        &mut self,
        target: SourceTarget,
        revision: Revision,
    ) -> Result<(), OperationError> {
        self.require_view(revision)?;
        if self.view.render_mode != RenderMode::RenderedMarkdown || !self.can_preview_markdown() {
            return self.jump(target);
        }

        let mut next = self.view.clone();
        next.render_mode = RenderMode::SplitMarkdown;
        let doc = Self::read_document(&self.session, &next, &self.files, &mut self.tab_syntax)?;
        let Some((page, diff)) = doc
            .as_ref()
            .and_then(|d| Some((d, d.source_diff.as_ref()?)))
        else {
            return Err(OperationError::InvalidInput {
                detail: "The document has no source diff.".into(),
            });
        };
        diff.resolve(target, None)
            .map_err(|error| OperationError::InvalidInput {
                detail: error.to_string(),
            })?;
        let view = self.select_view(page.path.clone(), revision, Some(next.render_mode))?;
        let from = self.location();
        self.install_view(view, doc);
        self.jump_with_history(target, false)?;
        self.history.remember(from);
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
    pub(super) fn preview_file(&mut self, path: RepoRelativePath) -> Result<(), OperationError> {
        let view = self.select_view_with_intent(path, self.view.view_revision, None, true)?;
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
        let mode = (path.is_markdown() && self.view.render_mode != RenderMode::SplitMarkdown)
            .then_some(RenderMode::PlainSource);
        let switch = self.view.selected_file.as_ref() != Some(&path)
            || mode.is_some_and(|m| m != self.view.render_mode)
            || self
                .class_selection()
                .is_some_and(|selection| selection != ClassSelection::default());
        let from = switch.then(|| self.location()).flatten();
        let view = self.select_view_with_intent(path, revision, mode, switch)?;
        self.replace_view(view)?;
        // Cross-file targets use default listing coordinates. A cached tab
        // can restore an individual method, Java or raw offsets instead.
        if self
            .class_selection()
            .is_some_and(|selection| selection != ClassSelection::default())
        {
            self.select_class(&ClassSelection::default())?;
        }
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
        self.select_view_with_intent(path, expected_revision, mode, false)
    }
    pub(super) fn select_view_with_intent(
        &self,
        path: RepoRelativePath,
        expected_revision: Revision,
        mode: Option<RenderMode>,
        preview: bool,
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
            preview,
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
    pub(super) fn set_layout(
        &mut self,
        update: LayoutUpdate,
        expected_revision: Revision,
    ) -> Result<(), OperationError> {
        let view = ViewLayoutOperation::execute(
            &self.store,
            &ViewLayoutRequest {
                session_id: self.session.session_id.clone(),
                view_id: self.view.view_id.clone(),
                expected_revision,
                update,
            },
        )?;
        self.apply_view(view)
    }

    pub(super) fn rebuild_matches(&mut self) {
        self.cursor.clear();
        self.explorer_first = None;
        self.explorer_target = if self.file_filter.is_empty() {
            self.view.explorer_anchor.clone()
        } else {
            None
        };
        self.matching_files.clear();
        self.content_counts = ContentCounts::default();
        self.jar_counts = self
            .session
            .source
            .jars
            .as_ref()
            .map(|_| JarCounts::default());
        let matches = self.file_filter.predicate();
        for (index, file) in self.files.iter().enumerate() {
            if matches(
                &file.path,
                file.old_path.as_ref(),
                file.change_kind,
                file.status,
            ) {
                if let (Some(jar), Some(counts)) = (&file.jar, &mut self.jar_counts) {
                    counts.record(jar.kind);
                }
                if !self.file_filter.matches_jar(file.jar.as_ref()) {
                    continue;
                }
                self.content_counts.record(file);
                if self.file_filter.content.is_none_or(|want| {
                    want.matches(
                        file.text_equivalence,
                        file.java_spacing,
                        file.rust_formatting,
                    )
                }) {
                    self.matching_files.push(index);
                }
            }
        }
        let sort = self.view.explorer_sort;
        self.matching_files.sort_unstable_by(|&a, &b| {
            let a = &self.files[a];
            let b = &self.files[b];
            sort.rank(a.change_kind)
                .cmp(&sort.rank(b.change_kind))
                .then_with(|| a.path.cmp(&b.path))
        });
    }

    pub(super) fn display_mode(&self) -> RenderMode {
        self.document
            .as_ref()
            .map_or(self.view.render_mode, |doc| doc.render_mode)
    }

    pub(super) fn class_selection(&self) -> Option<ClassSelection> {
        Some(self.document.as_ref()?.class.as_ref()?.selection.clone())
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
            .iter()
            .position(|&i| &self.files[i].path == path)
    }

    pub fn step_changed_file(&mut self, forward: bool) {
        if let Err(e) = self.step_file(forward, self.view.view_revision) {
            self.selection_error = Some(e.to_string());
        }
    }

    pub(super) fn step_file(
        &mut self,
        forward: bool,
        revision: Revision,
    ) -> Result<(), OperationError> {
        let len = self.matching_files.len();
        if len == 0 {
            return Err(OperationError::InvalidInput {
                detail: "No files match this filter.".into(),
            });
        }
        let sort = self.view.explorer_sort;
        let position = match self.view.selected_file.as_ref() {
            None => Err(0),
            Some(path) => {
                if let Some(exact) = self
                    .matching_files
                    .iter()
                    .position(|&i| &self.files[i].path == path)
                {
                    Ok(exact)
                } else if let Some(current) = self.current_file() {
                    self.matching_files.binary_search_by(|&i| {
                        let item = &self.files[i];
                        sort.rank(item.change_kind)
                            .cmp(&sort.rank(current.change_kind))
                            .then_with(|| item.path.cmp(&current.path))
                    })
                } else {
                    Err(0)
                }
            }
        };
        // A progress filter can hide the selected file immediately after it
        // is marked. Continue from that place in the sorted file list.
        let next = match (forward, position) {
            (true, Ok(i)) => (i + 1) % len,
            (true, Err(i)) => i % len,
            (false, Ok(i) | Err(i)) => i.checked_sub(1).unwrap_or(len - 1),
        };
        let file = &self.files[self.matching_files[next]];
        let view = self.select_view_with_intent(file.path.clone(), revision, None, true)?;
        self.apply_view(view)
    }
    fn detail(&self, draft_id: DraftId) -> Result<DraftDetail, OperationError> {
        let detail = DraftGetOperation::execute(
            &self.store,
            DraftGetRequest {
                session_id: self.session.session_id.clone(),
                draft_id,
            },
        )?;
        if detail.session_revision != self.session.session_revision {
            return Err(StoreError::RevisionConflict {
                entity: "session".into(),
                id: self.session.session_id.to_string(),
                expected: self.session.session_revision,
                actual: detail.session_revision,
            }
            .into());
        }
        Ok(detail)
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
            self.reveal_comment(&detail.anchor)?;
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
                side: anchor.side,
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
            ReviewAction::Class {
                selection,
                expected_view_revision,
            } => {
                self.require_view(expected_view_revision)?;
                self.select_class(&selection)
            }
            ReviewAction::Find(action) => self.find(action),
            ReviewAction::SetLayout {
                update,
                expected_view_revision,
            } => self.set_layout(update, expected_view_revision),
            ReviewAction::SetDiff {
                update,
                expected_view_revision,
            } => self.set_diff(update, expected_view_revision),
            ReviewAction::ExpandDiff { head_line } => self.expand_diff(head_line),
            ReviewAction::Jump(target) => self.jump(target),
            ReviewAction::RevealSource {
                target,
                expected_view_revision,
            } => self.reveal_source(target, expected_view_revision),
            ReviewAction::Filter(filter) => {
                self.file_filter = filter;
                self.rebuild_matches();
                Ok(())
            }
            ReviewAction::SelectFile {
                path,
                expected_view_revision,
            } => self.select_file(path, Some(expected_view_revision)),
            ReviewAction::FocusExplorer {
                focus,
                expected_view_revision,
            } => self.focus_explorer(focus, expected_view_revision),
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
            message: match e {
                OperationError::Store(StoreError::RevisionConflict { entity, id, .. }) => {
                    match entity.as_str() {
                        "session" => format!(
                            "Check session_revision for session {id} in window show before retrying."
                        ),
                        "view" => format!(
                            "Check view_revision for view {id} in window show or compare_picker.targets."
                        ),
                        _ => e.to_string(),
                    }
                }
                OperationError::InvalidInput { detail } => detail.clone(),
                _ => e.to_string(),
            },
            expected_revision,
            actual_revision,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::test_review::markdown_fixture;
    use tempfile::TempDir;
    fn fixture() -> (TempDir, ReviewWindowState) {
        markdown_fixture("Passage\n")
    }
    #[test]
    fn status_sort_preserves_file_position_and_stepping_order() {
        use crate::domain::ExplorerAction;
        use crate::domain::ExplorerSort;
        use crate::domain::FileChangeKind;
        use crate::gui::test_review::source_changes;

        let (_dir, mut state) = source_changes(
            Some("before\n"),
            "after\n",
            &["a_deleted.md", "b_modified.md", "c_added.md"],
        );
        state.files[0].change_kind = FileChangeKind::Deleted;
        state.files[1].change_kind = FileChangeKind::Modified;
        state.files[2].change_kind = FileChangeKind::Added;
        state
            .configure_explorer(
                ExplorerAction::Sort(ExplorerSort::Status),
                state.view.view_revision,
            )
            .unwrap();
        let ordered: Vec<&str> = state
            .matching_files
            .iter()
            .map(|&i| state.files[i].path.as_str())
            .collect();
        assert_eq!(ordered, ["c_added.md", "b_modified.md", "a_deleted.md"]);

        state
            .select_file(RepoRelativePath::parse("c_added.md").unwrap(), None)
            .unwrap();
        assert_eq!(state.file_position(), Some(0));

        state.step_changed_file(true);
        assert_eq!(
            state
                .view
                .selected_file
                .as_ref()
                .map(RepoRelativePath::as_str),
            Some("b_modified.md")
        );
        assert_eq!(state.file_position(), Some(1));

        state.step_changed_file(true);
        assert_eq!(
            state
                .view
                .selected_file
                .as_ref()
                .map(RepoRelativePath::as_str),
            Some("a_deleted.md")
        );
        assert_eq!(state.file_position(), Some(2));

        state.step_changed_file(false);
        assert_eq!(
            state
                .view
                .selected_file
                .as_ref()
                .map(RepoRelativePath::as_str),
            Some("b_modified.md")
        );
        assert_eq!(state.file_position(), Some(1));
    }

    #[test]
    fn preview_slot_is_reused_until_kept_and_find_toggles() {
        use crate::window_ipc::FindAction;
        use std::slice;

        let (_dir, mut state) = fixture();
        let a = state.files[0].path.clone();
        let b = state.files[1].path.clone();
        let rev = state.view.view_revision;
        state.tab(TabAction::CloseAll, rev).unwrap();
        state.preview_file(a.clone()).unwrap();
        assert_eq!(state.view.preview_tab, Some(a.clone()));
        state.preview_file(b.clone()).unwrap();
        assert_eq!(state.view.open_tabs, slice::from_ref(&b));
        assert_eq!(state.view.preview_tab, Some(b.clone()));
        state
            .tab(TabAction::Keep(None), state.view.view_revision)
            .unwrap();
        state.preview_file(a.clone()).unwrap();
        assert_eq!(state.view.open_tabs, [b, a.clone()]);
        let stored = state
            .store
            .load_view(&state.view.session_id, &state.view.view_id)
            .unwrap();
        assert_eq!(stored.preview_tab, Some(a));
        state.find(FindAction::Toggle).unwrap();
        assert!(state.find_bar.is_some());
        state.find(FindAction::Toggle).unwrap();
        assert!(state.find_bar.is_none());
    }

    #[test]
    fn snapshots_keep_editor_and_view_on_one_revision_across_external_writes() {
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
        state.editor.body = "private first version".into();
        state.save_draft().unwrap();
        let id = state.editor.draft_id.clone().unwrap();
        let session_id = state.session.session_id.clone();
        let (snapshot, view, files) = ReviewSnapshot::open(
            &state.store,
            ViewShowRequest {
                session_id: session_id.clone(),
                view_id: state.view.view_id.clone(),
            },
        )
        .unwrap();
        let revision = snapshot.session.session_revision;
        assert_eq!(view.session_revision, revision);
        assert_eq!(files, state.files);
        assert!(!format!("{snapshot:?}").contains("private first version"));

        DraftUpdateOperation::execute(
            &state.store,
            DraftUpdateRequest {
                session_id: session_id.clone(),
                draft_id: id.clone(),
                body: "external update".into(),
                expected_revision: revision,
            },
        )
        .unwrap();
        assert!(matches!(
            state.open_draft_in_editor(id.clone()),
            Err(OperationError::Store(StoreError::RevisionConflict { .. }))
        ));
        assert_eq!(state.editor.body, "private first version");
        let detail = snapshot.detail(&id).unwrap();
        assert_eq!(detail.session_revision, revision);
        assert_eq!(detail.body, "private first version");

        let (fresh, changes) =
            ReviewSnapshot::refresh(&state.store, &snapshot.session, &files).unwrap();
        assert!(changes.is_none());
        assert_eq!(fresh.detail(&id).unwrap().body, "external update");
        assert_eq!(fresh.detail(&id).unwrap().staleness, DraftStaleness::Fresh);
        state.reload_from_store().unwrap();
        assert_eq!(state.editor.body, "external update");
        assert_eq!(state.session, fresh.session);
        assert_eq!(state.session.session_revision, state.view.session_revision);

        state
            .store
            .mutate_session(&session_id, fresh.session.session_revision, |stored| {
                stored.comparison.head = stored.comparison.merge_base.clone();
                Ok(())
            })
            .unwrap();
        let (replaced, changes) =
            ReviewSnapshot::refresh(&state.store, &fresh.session, &files).unwrap();
        assert_eq!(changes.unwrap(), []);
        assert_eq!(
            replaced.detail(&id).unwrap().staleness,
            DraftStaleness::StaleComparisonChanged
        );
        state.reload_from_store().unwrap();
        assert_eq!(state.session, replaced.session);
        assert_eq!(state.view.session_revision, state.session.session_revision);
        assert!(state.files.is_empty() && state.document.is_none());
        assert_eq!(state.editor.body, "external update");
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
