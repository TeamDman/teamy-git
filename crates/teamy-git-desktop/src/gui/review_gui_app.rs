use super::AttachedReviewSession;
use super::BatchTask;
use super::CheckPicker;
use super::CloseState;
use super::CommandPalette;
use super::CompareBrowser;
use super::DefinitionPicker;
use super::FindBar;
use super::LauncherAction;
use super::LauncherScreen;
use super::LiveWindowCapture;
use super::PaletteAction;
use super::PendingExplorerPage;
use super::PendingResize;
use super::PendingScreen;
use super::PendingWork;
use super::PickerAction;
use super::ReposActivityState;
use super::ReviewPicker;
use super::ReviewWindowState;
use super::Screen;
use super::SearchPicker;
use super::SessionLauncherState;
use super::UiAction;
use super::WorkKind;
use super::content_zoom::ReaderZoom;
use super::keybinding::Hotkeys;
use super::source_rows::SourceRows;
use super::teamy_git_changed_files_view::FOLDER_TREE_TABLE_ID;
use super::teamy_git_review_section::TeamyGitReviewSection;
use super::teamy_git_route::TeamyGitRoute;
#[cfg(windows)]
use super::windows_picker;
use crate::domain::ChoiceAction;
use crate::domain::DefinitionScope;
use crate::domain::ExplorerAction;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use crate::operations::OperationError;
use crate::store::SessionStore;
#[cfg(windows)]
use crate::window_ipc::ChoiceRequest;
use crate::window_ipc::CommandPaletteSnapshot;
use crate::window_ipc::CompareAction;
use crate::window_ipc::DefinitionAction;
use crate::window_ipc::ExportAction;
use crate::window_ipc::IncomingWindowRequest;
use crate::window_ipc::LauncherOptions;
use crate::window_ipc::LiveEditorSnapshot;
use crate::window_ipc::LiveWindowSnapshot;
use crate::window_ipc::ReviewAction;
use crate::window_ipc::ShellRailMode;
use crate::window_ipc::ShellRailsUpdate;
use crate::window_ipc::WindowDisplay;
use crate::window_ipc::WindowIpcServerHandle;
use crate::window_ipc::WindowRpcErrorKind as Kind;
use crate::window_ipc::WindowRpcRequest as Request;
use crate::window_ipc::WindowRpcResponse as Response;
use crate::window_ipc::WindowState;
use cloud_terrastodon_ui_shell::cross_window_tab_drag::CrossWindowTabDrag;
use cloud_terrastodon_ui_shell::portal_shell::PortalShell;
use cloud_terrastodon_ui_shell::portal_shell_host::PortalShellHost;
use cloud_terrastodon_ui_shell::portal_tabs::PortalTabs;
use cloud_terrastodon_ui_shell::reflected_table_tree_state::ReflectedTableTreeState;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use cloud_terrastodon_ui_shell::sidebar_state::SidebarState;
use cloud_terrastodon_ui_shell::window_placement::WindowPlacement;
use cloud_terrastodon_ui_shell::window_placement_tracker::WindowPlacementTracker;
#[cfg(windows)]
use cloud_terrastodon_ui_shell::windows_focus_sync::WindowsFocusSync;
use eframe::egui::Context;
use eframe::egui::Id;
use eframe::egui::RawInput;
use eframe::egui::Ui;
use eframe::egui::ViewportCommand;
use eframe::glow;
use std::collections::HashMap;
use std::collections::HashSet;
use std::fmt;
use std::mem;
#[cfg(windows)]
use std::num::NonZeroIsize;
use std::process;
use std::time::Instant;
use teamy_git_review::hotkeys::ActionId;
use tokio::sync::mpsc;
use tokio::sync::oneshot;

pub struct ReviewGuiApp {
    #[cfg(windows)]
    owner: Option<NonZeroIsize>,
    server: WindowIpcServerHandle,
    ipc_rx: mpsc::Receiver<IncomingWindowRequest>,
    pub(super) ctx: Context,
    store: SessionStore,
    pub(super) hotkeys: Hotkeys,
    pub(super) zoom: ReaderZoom,
    pub(super) launcher: LauncherScreen,
    pub(super) repos_activity: ReposActivityState,
    pub(super) active: Option<AttachedReviewSession>,
    pub(super) open_reviews: HashMap<SessionId, AttachedReviewSession>,
    pub(super) tabs: PortalTabs<TeamyGitRoute>,
    pub(super) cross_window_drag: Option<CrossWindowTabDrag>,
    pub(super) shell_actions: Vec<LauncherAction>,
    pub(super) shell_opens: Vec<ShellTabOpen<TeamyGitRoute>>,
    pub(super) selected_reviews: HashMap<Id, bool>,
    pub(super) selected_changed_files: HashMap<Id, bool>,
    pub(super) hover_preview_candidate: Option<(RepoRelativePath, f64)>,
    previous: Option<(SessionId, ViewId)>,
    pub(super) pending: Option<PendingScreen>,
    resize: Option<PendingResize>,
    pub(super) inspect: Option<PendingExplorerPage>,
    close: CloseState,
    pub(super) commands: Option<CommandPalette>,
    compare: CompareBrowser,
    pub(super) notice: Option<String>,
    omit_tooltips: bool,
    pub(super) display: WindowDisplay,
    pub(super) window_placement: WindowPlacementTracker,
    #[cfg(windows)]
    pub(super) windows_focus_sync: WindowsFocusSync,
}

impl fmt::Debug for ReviewGuiApp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReviewGuiApp")
            .field("display", &self.display)
            .field("tab_count", &self.tabs.len())
            .field("active_route", self.tabs.active())
            .field("open_reviews", &self.open_reviews.len())
            .finish_non_exhaustive()
    }
}

impl eframe::App for ReviewGuiApp {
    fn raw_input_hook(&mut self, ctx: &Context, raw_input: &mut RawInput) {
        self.route_zoom(ctx, raw_input);
        #[cfg(windows)]
        if self.display == WindowDisplay::Native {
            self.windows_focus_sync.sync(ctx, raw_input);
        }
    }

    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if self.display == WindowDisplay::Native {
            self.window_placement.sync_placement(ctx, Instant::now());
        }
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        #[cfg(windows)]
        if self.display == WindowDisplay::Native {
            self.owner = windows_picker::owner(frame);
        }
        #[cfg(not(windows))]
        let _ = frame;
        if self.display == WindowDisplay::Native {
            self.window_placement.sync_frame(ui.ctx(), Instant::now());
        }
        self.draw(ui);
    }

    fn on_exit(&mut self, _gl: Option<&glow::Context>) {
        self.zoom.flush(&mut self.notice);
        if self.display == WindowDisplay::Native {
            self.window_placement.flush_on_exit();
        }
    }
}

impl ReviewGuiApp {
    pub(super) fn draw(&mut self, ui: &mut Ui) {
        // An egui frame may need several layout passes. Commands queued after
        // a capture must wait until its final pass has reached the renderer.
        if self.ctx.current_pass_index() == 0 {
            self.omit_tooltips = false;
            self.begin_frame();
        }
        if !matches!(self.close, CloseState::Open)
            || self.commands.is_some()
            || self.hotkeys.editing()
            || self.compare.picker.is_some()
            || self
                .active
                .as_ref()
                .is_some_and(|a| a.picker.is_some() || a.game_tests.is_some())
            || self.pending.is_some()
        {
            ui.disable();
        }
        super::content_zoom::clear_viewports(&self.ctx);
        PortalShell::draw(self, ui);
        for open in mem::take(&mut self.shell_opens) {
            let _ = self.apply_tab_open(ui, open);
        }
        let actions = mem::take(&mut self.shell_actions);
        for action in actions {
            if self.pending.is_none() {
                self.launcher_action(action);
            }
        }
        if self.hotkeys.editing() {
            super::hotkeys_view::editor(&self.ctx, &mut self.hotkeys);
        } else if let Some(active) = &mut self.active
            && active.game_tests.is_some()
        {
            active.test_dialog(&mut self.notice);
        } else if self.commands.is_some() {
            self.show_commands();
        } else if let Some(picker) = &mut self.compare.picker {
            if self.pending.is_none()
                && matches!(self.close, CloseState::Open)
                && let Some(action) = picker.show(&self.ctx, self.compare.error.as_deref())
            {
                self.compare_action(action, None);
            }
        } else {
            self.show_picker();
        }
        if self.pending.as_ref().is_some_and(|p| p.modal)
            && self.ctx.input(|i| i.viewport().close_requested())
        {
            self.ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        self.close.show(
            &self.ctx,
            self.active.as_mut().map(|a| &mut a.state),
            &mut self.notice,
        );
        if !self.hotkeys.editing() && self.commands.is_none() && self.can_show_commands() {
            self.zoom.toast(&self.ctx);
        }
        if self.omit_tooltips {
            LiveWindowCapture::omit_tooltips(&self.ctx);
        }
        if !self.ctx.will_discard()
            && let Some(pending) = self.inspect.take()
        {
            pending.finish(self.active.as_mut(), self.server.window_id());
        }
    }

    /// Keep `self.active` aligned with the active shell tab while caching other open
    /// review tabs in `self.open_reviews` for multi-review tabs and split views.
    pub(super) fn sync_active_tab_session(&mut self) {
        let active_route = self.tabs.active().clone();
        let target_session = active_route.session_id().cloned();
        let current_session = self
            .active
            .as_ref()
            .map(|active| active.state.session.session_id.clone());
        if current_session != target_session {
            if self.dirty() {
                // Keep dirty draft edits attached until saved or discarded.
                if let Some(current_id) = current_session {
                    let route = match self
                        .active
                        .as_ref()
                        .and_then(|active| active.state.view.selected_file.clone())
                    {
                        Some(path) => TeamyGitRoute::review_file(current_id, path),
                        None => TeamyGitRoute::review(current_id),
                    };
                    self.tabs.open_kept(route);
                    self.notice = Some(Self::DIRTY_HINT.into());
                }
                return;
            }
            if let Some(previous) = self.active.take() {
                let id = previous.state.session.session_id.clone();
                self.previous = Some((id.clone(), previous.state.view.view_id.clone()));
                self.open_reviews.insert(id, previous);
            }
            if let Some(next_id) = target_session {
                self.active = self.open_reviews.remove(&next_id);
            }
        }
        if let TeamyGitRoute::ReviewFile { path, .. } = active_route
            && !self.dirty()
            && let Some(active) = &mut self.active
            && active.state.view.selected_file.as_ref() != Some(&path)
            && let Err(error) = active.state.select_file(path, None)
        {
            self.notice = Some(error.to_string());
        }
        let open_ids: HashSet<SessionId> = self
            .tabs
            .iter()
            .filter_map(|(_, tab, _)| tab.target().session_id().cloned())
            .collect();
        self.open_reviews.retain(|id, _| open_ids.contains(id));
    }
}

impl ReviewGuiApp {
    /// An explicit session opens the live view operated by window commands.
    /// Auto-resume and the review inventory keep the full-width changes view.
    pub(super) fn open_attached_reader(&mut self) {
        if let Some(review) = &self.active {
            let session_id = review.state.session.session_id.clone();
            let route =
                TeamyGitRoute::review_section(session_id.clone(), TeamyGitReviewSection::Reader);
            if self.tabs.active().session_id() == Some(&session_id) {
                self.tabs.replace_current(route);
            } else {
                self.tabs.open_kept(route);
            }
        }
    }

    /// The shell normally loads the file named by its route on every redraw.
    /// When a live operation has just selected a file, follow that selection
    /// before the next redraw can restore the old path and write another revision.
    fn present_review_selection(&mut self, explorer: bool) {
        let Some(review) = &self.active else { return };
        let session_id = &review.state.session.session_id;
        let current = self.tabs.active();
        if current.session_id() != Some(session_id) {
            return;
        }
        let next = if !explorer
            && matches!(current, TeamyGitRoute::ReviewFile { .. })
            && let Some(path) = &review.state.view.selected_file
        {
            TeamyGitRoute::review_file(session_id.clone(), path.clone())
        } else {
            TeamyGitRoute::review_section(session_id.clone(), TeamyGitReviewSection::Reader)
        };
        if current != &next {
            self.tabs.navigate_current(next);
        }
    }

    fn follow_file_tab(&mut self) {
        if matches!(self.tabs.active(), TeamyGitRoute::ReviewFile { .. }) {
            self.present_review_selection(false);
        }
    }

    fn present_reader_action(&mut self, action: UiAction) {
        match action {
            UiAction::FindFile
            | UiAction::FocusExplorer
            | UiAction::RevealFile
            | UiAction::ToggleExplorer => self.present_review_selection(true),
            UiAction::FindText
            | UiAction::NextMatch
            | UiAction::PreviousMatch
            | UiAction::ToggleDrafts
            | UiAction::GoToLine
            | UiAction::NextChange
            | UiAction::PreviousChange
            | UiAction::NextChangedFile
            | UiAction::PreviousChangedFile
            | UiAction::MarkReviewedAndAdvance
            | UiAction::ToggleRenderMode
            | UiAction::ToggleMarkdownSplit
            | UiAction::ToggleContext
            | UiAction::ToggleWrap
            | UiAction::ToggleSplit => self.present_review_selection(false),
            _ => self.follow_file_tab(),
        }
    }

    fn begin_frame(&mut self) {
        LiveWindowCapture::handle_events(&self.ctx);
        self.finish_switch();
        self.repos_activity.poll();
        if *self.tabs.active() != TeamyGitRoute::Hotkeys && self.hotkeys.recording_search() {
            self.hotkeys.stop_search_recording();
        }
        let now = Instant::now();
        self.hotkeys.poll(&self.ctx, now);
        let context = self.hotkey_context();
        let actions = self.hotkeys.take_actions_at(&self.ctx, context, now);
        if self.pending.is_none()
            && matches!(self.close, CloseState::Open)
            && let Some(active) = &mut self.active
        {
            let before_path = active.state.view.selected_file.clone();
            let before_layout = active.state.view.explorer_layout;
            active.poll(&self.ctx, &mut self.notice, &actions);
            let after_layout = active.state.view.explorer_layout;
            let changed_file = before_path != active.state.view.selected_file;
            if after_layout != before_layout {
                let session_id = active.state.session.session_id.clone();
                if matches!(
                    self.tabs.active(),
                    TeamyGitRoute::Review {
                        session_id: current,
                        section,
                    } if current == &session_id && section.is_changes_view()
                ) {
                    self.tabs.replace_current(TeamyGitRoute::review_section(
                        session_id,
                        TeamyGitReviewSection::for_layout(after_layout),
                    ));
                }
            }
            if changed_file {
                self.follow_file_tab();
            }
        }
        for action in actions {
            self.window_shortcut(action);
        }
        self.zoom.begin(
            &self.ctx,
            &mut self.notice,
            self.active.is_some() || self.hotkeys.shortcuts_suspended(),
        );
        if let Some(resize) = self.resize.take() {
            self.resize = resize.poll(&self.ctx, || self.snapshot());
        }
        self.dispatch();
        if !self.ipc_rx.is_empty() {
            self.ctx.request_repaint();
        }
    }

    fn window_shortcut(&mut self, action: ActionId) {
        match action {
            ActionId::Compare => self.compare_action(CompareAction::Resume, None),
            ActionId::Commands => self.commands = Some(CommandPalette::new(String::new())),
            ActionId::OpenReview if self.dirty() => self.notice = Some(Self::DIRTY_HINT.into()),
            ActionId::OpenReview => self.return_to_launcher(LauncherOptions::default(), None),
            ActionId::Submit => {
                if let Some(action) = self.launcher.form.primary_action() {
                    self.launcher_action(action);
                }
            }
            ActionId::FindRepository => {
                let picker = if self.launcher.form.workspace.roots.is_empty() {
                    LauncherPicker::Projects
                } else {
                    LauncherPicker::Workspace
                };
                self.tabs
                    .replace_current(TeamyGitRoute::CreateReview(LauncherMode::Commits));
                self.launcher_action(LauncherAction::Pick(picker));
            }
            // Poll already applied the operation. Only route the resulting view here.
            ActionId::Reader(action) => self.present_reader_action(action),
            ActionId::Comment | ActionId::Shell(_) => {}
        }
    }

    pub(super) const DIRTY_HINT: &str = "Save or discard draft edits before switching sessions";

    pub(super) fn dirty(&self) -> bool {
        self.active.as_ref().is_some_and(|a| a.state.editor.dirty)
    }

    pub(super) fn new(
        store: SessionStore,
        launcher: SessionLauncherState,
        active: Option<ReviewWindowState>,
        notice: Option<String>,
        server: WindowIpcServerHandle,
        ipc_rx: mpsc::Receiver<IncomingWindowRequest>,
        ctx: Context,
    ) -> Self {
        let placement_path = store.app_home().0.join(WindowPlacement::DEFAULT_FILE_NAME);
        let mut tabs = PortalTabs::<TeamyGitRoute>::default();
        let active = active.map(|state| {
            let section = TeamyGitReviewSection::for_layout(state.view.explorer_layout);
            tabs.open_kept(TeamyGitRoute::review_section(
                state.session.session_id.clone(),
                section,
            ));
            AttachedReviewSession::attach(state, &ctx)
        });
        Self {
            #[cfg(windows)]
            owner: None,
            active,
            open_reviews: HashMap::new(),
            tabs,
            cross_window_drag: None,
            shell_actions: Vec::new(),
            shell_opens: Vec::new(),
            selected_reviews: HashMap::new(),
            selected_changed_files: HashMap::new(),
            hover_preview_candidate: None,
            hotkeys: Hotkeys::new(store.app_home(), &ctx),
            zoom: ReaderZoom::new(store.app_home(), &ctx),
            store,
            launcher: LauncherScreen {
                form: launcher,
                ..LauncherScreen::default()
            },
            repos_activity: ReposActivityState::default(),
            notice,
            server,
            ipc_rx,
            ctx,
            previous: None,
            pending: None,
            resize: None,
            inspect: None,
            close: CloseState::default(),
            commands: None,
            compare: CompareBrowser::default(),
            omit_tooltips: false,
            display: WindowDisplay::Native,
            window_placement: WindowPlacementTracker::new(
                placement_path,
                [PendingResize::MIN_SIZE.x, PendingResize::MIN_SIZE.y],
            ),
            #[cfg(windows)]
            windows_focus_sync: WindowsFocusSync::default(),
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::too_many_lines,
        reason = "Viewport extents are rounded nonnegative physical pixels and snapshot maps every live UI field directly"
    )]
    fn snapshot(&self) -> LiveWindowSnapshot {
        let window_id = self.server.window_id();
        let active = self.active.as_ref().map(|a| &a.state);
        let picker = self.active.as_ref().and_then(|a| a.picker.as_ref());
        let launcher = active.is_none().then_some(&self.launcher);
        let tags = launcher.and_then(|l| l.form.tag_prefixes());
        let rows = active.and_then(ReviewWindowState::diff_rows);
        let scale = self.ctx.pixels_per_point();
        let size = self.ctx.viewport_rect().size() * scale;
        LiveWindowSnapshot {
            compare_picker: self.compare.snapshot(),
            command_palette: self.command_snapshot(active),
            window_id: window_id.clone(),
            pid: process::id(),
            display: self.display,
            state: self.window_state(),
            provenance: StateProvenance::Live {
                window_id: window_id.to_string(),
            },
            launcher_mode: active.is_none().then_some(self.launcher.form.mode),
            workspace_root_count: self.launcher.form.workspace.roots.len(),
            pending_operation: self.pending_operation(),
            matching_jars: launcher.and_then(LauncherScreen::matching_jars),
            matching_folder_pairs: launcher.and_then(LauncherScreen::matching_folder_pairs),
            folder_pair: launcher.and_then(|l| l.form.single_pair().map(str::to_owned)),
            folder_batch: launcher.map_or_else(Vec::new, LauncherScreen::selected_batch),
            folder_base_commit: launcher.and_then(|l| l.form.git_folder_base().map(str::to_owned)),
            folder_base_prefix: launcher
                .and_then(|l| l.form.git_folder_prefix().map(str::to_owned)),
            folder_tag_prefix: tags.map(|(tag, _)| tag.to_owned()),
            folder_prefix: tags.map(|(_, folder)| folder.to_owned()),
            folder_tag_pins: launcher.map_or_else(Vec::new, LauncherScreen::selected_tag_pins),
            batch_progress: self.current_batch().map(BatchTask::snapshot),
            matching_pull_requests: launcher.and_then(LauncherScreen::matching_pull_requests),
            matching_repositories: launcher.and_then(LauncherScreen::matching_repositories),
            launcher_picker: launcher.and_then(LauncherScreen::picker_kind),
            commit_form: launcher.and_then(LauncherScreen::commit_form),
            revision_picker: launcher.and_then(LauncherScreen::revision_snapshot),
            choices: launcher.and_then(LauncherScreen::choice_snapshot),
            path_form: launcher.and_then(LauncherScreen::path_form),
            diff: active.map(|r| r.view.diff),
            displayed_source_rows: rows.map(SourceRows::len),
            hidden_context_lines: rows.map(|r| r.hidden),
            explorer_layout: active.map(|r| r.view.explorer_layout),
            explorer_sort: active.map(|r| r.view.explorer_sort),
            explorer_hover_preview: active.is_some_and(|r| r.view.explorer_hover_preview),
            explorer_focus: active.and_then(|r| r.cursor.row.clone()),
            explorer_anchor: active.and_then(|r| r.view.explorer_anchor.clone()),
            expanded_dirs: active.map_or_else(Vec::new, |r| r.view.expanded_dirs.clone()),
            visible_tree_rows: active
                .filter(|r| r.show_tree() && r.view.explorer_visible)
                .map(|r| r.tree_rows.len()),
            explorer_visible: active.is_some_and(|r| r.view.explorer_visible),
            drafts_visible: active.is_some_and(|r| r.view.drafts_visible),
            split_ratios: active.map(|r| r.view.split_ratios),
            file_filter: active.map(|r| r.file_filter.clone()),
            progress: active.map(ReviewWindowState::review_progress),
            matching_files: active.map_or(0, |r| r.matching_files.len()),
            content_counts: active.map(|r| r.content_counts),
            jar_counts: active.and_then(|r| r.jar_counts.clone()),
            jar: active.and_then(|r| r.current_file()?.jar.clone()),
            class_selection: active.and_then(ReviewWindowState::class_selection),
            java_source: active.and_then(ReviewWindowState::java_status),
            method_picker: picker
                .zip(active)
                .and_then(|(picker, state)| picker.method_snapshot(state)),
            definition_picker: picker
                .and_then(ReviewPicker::definitions)
                .map(DefinitionPicker::snapshot),
            markdown: self
                .active
                .as_ref()
                .and_then(AttachedReviewSession::markdown_snapshot)
                .map(Box::new),
            browser: picker
                .and_then(ReviewPicker::browser_snapshot)
                .map(Box::new),
            export: picker.and_then(ReviewPicker::export_snapshot),
            preview: picker
                .and_then(ReviewPicker::preview_snapshot)
                .map(Box::new),
            search_picker: picker
                .and_then(ReviewPicker::search)
                .map(SearchPicker::snapshot),
            check_picker: picker
                .and_then(ReviewPicker::checks)
                .map(CheckPicker::snapshot),
            source_position: active.and_then(ReviewWindowState::source_position),
            sfm_definition: self
                .active
                .as_ref()
                .and_then(|active| active.sfm_definition.snapshot()),
            find: active
                .and_then(|r| r.find_bar.as_ref())
                .map(FindBar::snapshot),
            selected_file: active.and_then(|r| r.view.selected_file.clone()),
            back_count: active.map_or(0, |state| state.history.back.len()),
            forward_count: active.map_or(0, |state| state.history.forward.len()),
            open_tabs: active.map_or_else(Vec::new, |r| r.view.open_tabs.clone()),
            preview_tab: active.and_then(|r| r.view.preview_tab.clone()),
            render_mode: active.map(ReviewWindowState::display_mode),
            dirty_draft_editor: self.dirty(),
            editor: self.editor_snapshot(),
            viewport_width_px: size.x.round() as u32,
            viewport_height_px: size.y.round() as u32,
            pixels_per_point: scale,
        }
    }

    fn command_snapshot(
        &self,
        active: Option<&ReviewWindowState>,
    ) -> Option<CommandPaletteSnapshot> {
        self.commands.as_ref().map(|palette| {
            palette.snapshot(&self.launcher.form, active, &self.hotkeys.current.registry)
        })
    }

    fn window_state(&self) -> WindowState {
        self.active.as_ref().map_or(
            WindowState::Launcher {
                saved_session_count: self.launcher.form.sessions.len(),
            },
            |review| WindowState::Review(review.state.identity()),
        )
    }

    fn pending_operation(&self) -> Option<String> {
        if self.close.busy() {
            Some("Closing window…".into())
        } else {
            self.pending.as_ref().map(|task| {
                task.work
                    .as_ref()
                    .map_or(task.label, PendingWork::label)
                    .to_owned()
            })
        }
    }

    fn current_batch(&self) -> Option<&BatchTask> {
        self.pending.as_ref()?.batch.as_ref()
    }

    fn editor_snapshot(&self) -> Option<LiveEditorSnapshot> {
        let r = &self.active.as_ref()?.state;
        let anchor = r.editor.pending_anchor.as_ref()?;
        Some(LiveEditorSnapshot {
            revision: r.editor.revision?,
            draft_id: r.editor.draft_id.clone(),
            path: anchor.path.clone(),
            side: anchor.side,
            blob_id: anchor.blob_id.clone(),
            byte_range: anchor.byte_range,
            conflict: r.editor.is_conflict,
            confirming_close: matches!(self.close, CloseState::Confirm),
        })
    }

    fn reload(&mut self, reply: oneshot::Sender<Response>) {
        let Some(active) = &mut self.active else {
            self.return_to_launcher(LauncherOptions::default(), Some(reply));
            return;
        };
        let response = match active.update_state(ReviewWindowState::reload_from_store) {
            Ok(()) => {
                self.follow_file_tab();
                Response::Snapshot(self.snapshot())
            }
            Err(error) => Response::error(Kind::Internal, error.to_string()),
        };
        let _ = reply.send(response);
    }

    /// Status remains available while changing screens. Capture can observe
    /// loading and confirmation states but must wait for viewport changes.
    fn blocked_request(&self, request: &Request) -> Option<&'static str> {
        match request {
            Request::Show => None,
            _ if self.close.busy() => Some("Window is closing"),
            _ if self.resize.is_some() => Some("Window is resizing"),
            Request::Capture
            | Request::CaptureWithoutTooltips
            | Request::ExplorerRows(_)
            | Request::CancelBatch
            | Request::CancelClass => None,
            _ if self.pending.is_some() => Some("A window operation is already in progress"),
            Request::Close(_) => None,
            _ if matches!(self.close, CloseState::Confirm) => {
                Some("Respond to the unsaved draft prompt before continuing")
            }
            Request::Export(ExportAction::Copy { .. })
                if self.display == WindowDisplay::Headless =>
            {
                Some(
                    "The clipboard is unavailable in headless mode. Use draft export --out to save Markdown.",
                )
            }
            Request::Review(ReviewAction::FocusExplorer { .. })
                if self.active.as_ref().is_some_and(|a| a.picker.is_some()) =>
            {
                Some("Close the open picker before moving Explorer focus.")
            }
            Request::Compare(_) | Request::Resize { .. } | Request::Rails(_) => None,
            _ if self.compare.picker.is_some() => {
                Some("Close the comparison first with window compare --dismiss")
            }
            Request::Submit => self.cannot_submit(),
            Request::Choices(_) if self.active.is_some() => {
                Some("Open the launcher before choosing a source.")
            }
            Request::Revisions(_) if self.active.is_some() => {
                Some("Open the launcher before choosing revisions.")
            }
            Request::Attach { .. }
            | Request::Launcher(_)
            | Request::LauncherBatch(_)
            | Request::LauncherJarBatch(_)
                if self.dirty() =>
            {
                Some(Self::DIRTY_HINT)
            }
            _ => None,
        }
    }

    fn next_request(&mut self) -> Option<IncomingWindowRequest> {
        while let Ok(incoming) = self.ipc_rx.try_recv() {
            if !incoming.request.keeps_palette_open() {
                self.commands = None;
            }
            if let Some(reason) = self.blocked_request(&incoming.request) {
                let _ = incoming
                    .reply
                    .send(Response::error(Kind::InvalidInput, reason));
            } else {
                return Some(incoming);
            }
        }
        None
    }

    #[expect(
        clippy::too_many_lines,
        reason = "Dispatches every WindowRpcRequest variant in one flat match"
    )]
    fn dispatch(&mut self) {
        while let Some(IncomingWindowRequest {
            request,
            reply,
            delivered,
        }) = self.next_request()
        {
            let picker =
                match request {
                    Request::Show => {
                        let _ = reply.send(Response::Snapshot(self.snapshot()));
                        continue;
                    }
                    Request::ExplorerRows(page) => {
                        if self.active.is_some()
                            && !matches!(
                                self.tabs.active(),
                                TeamyGitRoute::Review {
                                    section: TeamyGitReviewSection::Reader,
                                    ..
                                }
                            )
                        {
                            let _ = reply.send(Response::error(Kind::InvalidInput,
                            "Open Reader in the review sidebar to inspect visible Explorer rows."));
                            continue;
                        }
                        // Treat inspection as a frame boundary, just like capture.
                        self.inspect = Some(PendingExplorerPage { page, reply });
                        break;
                    }
                    Request::Capture | Request::CaptureWithoutTooltips => {
                        self.omit_tooltips = matches!(request, Request::CaptureWithoutTooltips);
                        LiveWindowCapture::request(&self.ctx, self.snapshot(), reply);
                        // Render this surface before applying further queued changes.
                        break;
                    }
                    Request::Close(action) => {
                        let response = match self.close.handle(
                            action,
                            self.active.as_mut().map(|a| &mut a.state),
                            delivered,
                        ) {
                            Ok(()) => Response::Snapshot(self.snapshot()),
                            Err(error) => ReviewWindowState::rpc_error(&error),
                        };
                        let _ = reply.send(response);
                        continue;
                    }
                    Request::Compare(action) => {
                        self.compare_action(action, Some(reply));
                        continue;
                    }
                    Request::Commands { query } => {
                        let _ = reply.send(self.configure_commands(query));
                        continue;
                    }
                    Request::Reload => {
                        self.reload(reply);
                        continue;
                    }
                    Request::CancelBatch => {
                        let _ = reply.send(self.cancel_work(WorkKind::Comparison));
                        continue;
                    }
                    Request::CancelClass => {
                        let _ = reply.send(self.cancel_work(WorkKind::Class));
                        continue;
                    }
                    Request::Submit => {
                        self.submit(Some(reply));
                        continue;
                    }
                    Request::Resize { width, height } => {
                        self.resize = PendingResize::begin(&self.ctx, width, height, reply);
                        continue;
                    }
                    Request::Rails(update) => {
                        self.apply_shell_rails(update);
                        let _ = reply.send(Response::Snapshot(self.snapshot()));
                        continue;
                    }
                    Request::Attach {
                        session_id,
                        view_id,
                    } => {
                        self.switch(session_id, view_id, Some(reply));
                        continue;
                    }
                    Request::Launcher(options)
                    | Request::LauncherBatch(options)
                    | Request::LauncherJarBatch(options) => {
                        self.return_to_launcher(options, Some(reply));
                        continue;
                    }
                    Request::Choices(options) => {
                        self.launcher_navigation(LauncherAction::Choices(options), Some(reply));
                        continue;
                    }
                    Request::Revisions(options) => {
                        self.launcher_navigation(LauncherAction::Revisions(options), Some(reply));
                        continue;
                    }
                    Request::Methods(action) => PickerAction::Methods(action),
                    Request::Definition(action) => PickerAction::Definition(action),
                    Request::Browse(action) => PickerAction::Browse(action),
                    Request::Preview(action) => PickerAction::Preview(action),
                    Request::Export(action) => PickerAction::Export(action),
                    Request::Links(action) => PickerAction::Links(action),
                    Request::Search(action) => PickerAction::Search(action),
                    Request::Checks(action) => PickerAction::Checks(action),
                    Request::Review(action) => {
                        self.review_action(action, reply);
                        // Relative scrolling must see the result of the previous command.
                        break;
                    }
                };
            self.picker_action(picker, Some(reply));
        }
    }

    fn apply_shell_rails(&mut self, update: ShellRailsUpdate) {
        let pane = self.tabs.active_pane();
        let resolve = |mode: ShellRailMode, current: SidebarState| match mode {
            ShellRailMode::Expanded => SidebarState::expanded(),
            ShellRailMode::Icons => SidebarState::icons_only(),
            ShellRailMode::Hidden => SidebarState {
                expanded: current.expanded,
                collapsed_vertically: true,
            },
        };
        if let Some(mode) = update.tabs {
            let current = self.tabs.pane_tabs_rail(pane);
            self.tabs.set_pane_tabs_rail(pane, resolve(mode, current));
        }
        if let Some(mode) = update.main {
            let current = PortalShell::main_nav_state(self, pane);
            PortalShell::set_main_nav_state(self, pane, resolve(mode, current));
        }
        if let Some(mode) = update.resource {
            let current = self.tabs.pane_resource_navigation(pane);
            self.tabs
                .set_pane_resource_navigation(pane, resolve(mode, current));
        }
        self.ctx.request_repaint();
    }

    fn cancel_work(&self, kind: WorkKind) -> Response {
        if kind == WorkKind::Class && self.active.is_none() {
            return Response::error(Kind::NoReviewAttached, "no review attached");
        }
        if kind == WorkKind::Comparison && self.current_batch().is_some_and(BatchTask::stop)
            || self
                .pending
                .as_ref()
                .and_then(|task| task.work.as_ref())
                .is_some_and(|work| work.kind == kind && work.stop())
        {
            Response::Snapshot(self.snapshot())
        } else {
            Response::error(
                Kind::InvalidInput,
                match kind {
                    WorkKind::Comparison => "No folder or JAR comparison is available to cancel.",
                    WorkKind::Class => "No Java source request is available to cancel.",
                },
            )
        }
    }

    fn cannot_submit(&self) -> Option<&'static str> {
        if self.active.is_some() {
            Some("Return to the launcher before submitting a review")
        } else if self.launcher.picker.is_some() {
            Some("Finish choosing a source before submitting the launcher form")
        } else {
            None
        }
    }

    fn review_action(&mut self, action: ReviewAction, reply: oneshot::Sender<Response>) {
        if let ReviewAction::Class {
            selection,
            expected_view_revision,
        } = action
        {
            self.picker_action(
                PickerAction::Class(selection, expected_view_revision),
                Some(reply),
            );
            return;
        }
        let show_explorer = matches!(
            &action,
            ReviewAction::Filter(_)
                | ReviewAction::FocusExplorer { .. }
                | ReviewAction::SetExplorerVisible { .. }
                | ReviewAction::SetLayout { .. }
                | ReviewAction::Explorer {
                    action: ExplorerAction::Visibility(_)
                        | ExplorerAction::Reveal
                        | ExplorerAction::RevealPath(_)
                        | ExplorerAction::Scroll(_)
                        | ExplorerAction::Sort(_),
                    ..
                }
        );
        let show_file = matches!(
            &action,
            ReviewAction::SelectFile { .. }
                | ReviewAction::Step { .. }
                | ReviewAction::Navigate { .. }
                | ReviewAction::Tab { .. }
                | ReviewAction::Find(_)
                | ReviewAction::Jump(_)
                | ReviewAction::RevealSource { .. }
                | ReviewAction::SetDiff { .. }
                | ReviewAction::ExpandDiff { .. }
                | ReviewAction::SetDraftsVisible { .. }
                | ReviewAction::SetRenderMode { .. }
        );
        let explorer_sync = match &action {
            ReviewAction::Explorer { action, .. } => match action {
                ExplorerAction::Layout(layout) => Some((Some(*layout), false)),
                ExplorerAction::ExpandAll
                | ExplorerAction::CollapseAll
                | ExplorerAction::Expand(_)
                | ExplorerAction::Collapse(_) => Some((None, true)),
                _ => None,
            },
            _ => None,
        };
        let response = match &mut self.active {
            None => Response::error(Kind::NoReviewAttached, "no review attached"),
            Some(active) => match active.update_state(|state| state.apply_action(action)) {
                Ok(()) => {
                    if let Some((next_layout, sync_expanded)) = explorer_sync {
                        if sync_expanded {
                            ReflectedTableTreeState::save(
                                &self.ctx,
                                Id::new(FOLDER_TREE_TABLE_ID),
                                &ReflectedTableTreeState {
                                    initialized: true,
                                    expanded: active
                                        .state
                                        .view
                                        .expanded_dirs
                                        .iter()
                                        .map(|dir| dir.as_str().to_owned())
                                        .collect(),
                                },
                            );
                        }
                        if let Some(layout) = next_layout
                            && let TeamyGitRoute::Review {
                                session_id,
                                section,
                            } = self.tabs.active().clone()
                            && section.is_changes_view()
                        {
                            self.tabs.replace_current(TeamyGitRoute::review_section(
                                session_id,
                                TeamyGitReviewSection::for_layout(layout),
                            ));
                        }
                    }
                    if show_explorer || show_file {
                        self.present_review_selection(show_explorer);
                    }
                    Response::Snapshot(self.snapshot())
                }
                Err(error) => ReviewWindowState::rpc_error(&error),
            },
        };
        let _ = reply.send(response);
    }

    fn configure_commands(&mut self, query: Option<String>) -> Response {
        if let Some(text) = &query {
            if !self.can_show_commands() {
                return Response::error(
                    Kind::InvalidInput,
                    "Close the current picker before opening commands",
                );
            }
            if text.chars().any(char::is_control) || text.chars().count() > 128 {
                return Response::error(
                    Kind::InvalidInput,
                    "Use a single line of up to 128 characters",
                );
            }
        }
        self.commands = query.map(CommandPalette::new);
        Response::Snapshot(self.snapshot())
    }

    pub(super) fn can_show_commands(&self) -> bool {
        self.pending.is_none()
            && self.compare.picker.is_none()
            && matches!(self.close, CloseState::Open)
            && self.active.as_ref().map_or_else(
                || self.launcher.picker.is_none(),
                |a| a.picker.is_none() && a.game_tests.is_none(),
            )
    }

    fn show_commands(&mut self) {
        if !self.can_show_commands() || self.ctx.input(|i| i.viewport().close_requested()) {
            self.commands = None;
            return;
        }
        let Some(action) = self.commands.as_mut().and_then(|commands| {
            commands.show(
                &self.ctx,
                &self.launcher.form,
                self.active.as_ref().map(|a| &a.state),
            )
        }) else {
            return;
        };
        self.commands = None;
        self.ctx.request_repaint();
        match action {
            PaletteAction::Dismiss => {}
            PaletteAction::Compare => self.compare_action(CompareAction::Resume, None),
            PaletteAction::Mode(mode) => self.launcher.form.mode = mode,
            PaletteAction::Pick(picker) => self.launcher_action(LauncherAction::Pick(picker)),
            PaletteAction::Refresh => self.launcher_action(LauncherAction::Refresh),
            PaletteAction::Submit => self.launcher_action(LauncherAction::Open),
            PaletteAction::Reviews => self.return_to_launcher(LauncherOptions::default(), None),
            PaletteAction::Reader(action) => {
                if let Some(active) = &mut self.active {
                    active.action(action, &mut self.notice);
                    self.present_reader_action(action);
                }
            }
            PaletteAction::Class(view) => {
                if let Some(active) = &self.active {
                    self.picker_action(active.state.class_view_action(view), None);
                }
            }
            PaletteAction::Comment => {
                if let Some(active) = &mut self.active {
                    active.start_comment(&mut self.notice);
                }
            }
        }
    }

    pub(super) fn compare_action(
        &mut self,
        action: CompareAction,
        reply: Option<oneshot::Sender<Response>>,
    ) {
        self.ctx.request_repaint();
        let active = self.active.as_ref().map(|a| a.state.identity());
        let result = if self.dirty() {
            Err(eyre::eyre!(Self::DIRTY_HINT))
        } else if self
            .active
            .as_ref()
            .map_or_else(|| self.launcher.picker.is_some(), |a| a.picker.is_some())
        {
            Err(eyre::eyre!(
                "Close the current picker before comparing reviews."
            ))
        } else {
            self.compare.start(&self.ctx, &self.store, action, active)
        };
        let response = match result {
            Ok(Some(mut pending)) => {
                pending.reply = reply;
                self.pending = Some(pending);
                return;
            }
            Ok(None) => Response::Snapshot(self.snapshot()),
            Err(error) => {
                if reply.is_none() {
                    self.show_picker_error(error.to_string());
                }
                Self::load_error(&error)
            }
        };
        if let Some(reply) = reply {
            let _ = reply.send(response);
        }
    }

    fn load_error(error: &eyre::Report) -> Response {
        if let Some(error) = error.downcast_ref::<OperationError>() {
            ReviewWindowState::rpc_error(error)
        } else {
            Response::error(Kind::InvalidInput, error.to_string())
        }
    }

    fn show_picker(&mut self) {
        if self.pending.is_some() || !matches!(self.close, CloseState::Open) {
            return;
        }
        let Some(active) = &mut self.active else {
            return;
        };
        let revision = active.state.view.view_revision;
        if let Some(action) = active
            .picker_action
            .take()
            .or_else(|| {
                active
                    .state
                    .navigator
                    .definition_to_open
                    .take()
                    .and_then(|(side, symbol)| {
                        (!active.pin_sfm_definition()).then_some(PickerAction::Definition(
                            DefinitionAction::Search {
                                side,
                                scope: DefinitionScope::Auto,
                                symbol,
                                jump_if_unique: Some(revision),
                            },
                        ))
                    })
            })
            .or_else(|| {
                active
                    .picker
                    .as_mut()
                    .and_then(|picker| picker.show(&self.ctx, &active.state))
            })
        {
            self.picker_action(action, None);
        }
    }

    fn picker_action(&mut self, action: PickerAction, reply: Option<oneshot::Sender<Response>>) {
        self.ctx.request_repaint();
        let response = match &mut self.active {
            None => Response::error(Kind::NoReviewAttached, "no review attached"),
            Some(active) => match active.handle_picker(&self.ctx, action) {
                Ok(Some(mut pending)) => {
                    pending.reply = reply;
                    self.pending = Some(pending);
                    return;
                }
                Ok(None) => {
                    self.follow_file_tab();
                    Response::Snapshot(self.snapshot())
                }
                Err(error) => {
                    if reply.is_none() {
                        self.show_picker_error(error.to_string());
                    }
                    ReviewWindowState::rpc_error(&error)
                }
            },
        };
        if let Some(reply) = reply {
            let _ = reply.send(response);
        }
    }

    fn show_picker_error(&mut self, message: String) {
        if self.compare.picker.is_some() {
            self.compare.error = Some(message);
        } else if let Some(picker) = self.active.as_mut().and_then(|a| a.picker.as_mut()) {
            picker.set_error(message);
        } else {
            self.notice = Some(message);
        }
    }

    pub(super) fn return_to_launcher(
        &mut self,
        options: LauncherOptions,
        reply: Option<oneshot::Sender<Response>>,
    ) {
        let store = self.store.clone();
        let launcher = self.launcher.clone();
        self.pending = Some(PendingScreen::start(
            self.ctx.clone(),
            "Loading reviews…",
            reply,
            move || launcher.configure(&store, options),
        ));
        self.ctx.request_repaint();
    }

    fn submit(&mut self, reply: Option<oneshot::Sender<Response>>) {
        let store = self.store.clone();
        let form = self.launcher.form.clone();
        if form.is_batch() || form.mode == LauncherMode::Jars {
            self.pending = Some(if form.is_batch() {
                BatchTask::start(&self.ctx, store, form, reply)
            } else {
                PendingWork::jars(&self.ctx, store, form, reply)
            });
            self.ctx.request_repaint();
            return;
        }
        self.pending = Some(PendingScreen::start(
            self.ctx.clone(),
            if form.mode == LauncherMode::Github {
                "Downloading pinned GitHub comparison…"
            } else {
                "Preparing comparison…"
            },
            reply,
            move || {
                let report = form.open(&store)?;
                Ok(Screen::Review(Box::new(ReviewWindowState::load(
                    store,
                    report.session_id,
                    report.view_id,
                )?)))
            },
        ));

        self.ctx.request_repaint();
    }

    fn launcher_action(&mut self, action: LauncherAction) {
        self.notice = None;
        match action {
            LauncherAction::Compare => self.compare_action(CompareAction::Resume, None),
            LauncherAction::Commands => self.commands = Some(CommandPalette::new(String::new())),
            LauncherAction::Resume(id) => self.switch(id, None, None),
            LauncherAction::Refresh => self.return_to_launcher(LauncherOptions::default(), None),
            LauncherAction::Back => {
                if let Some((id, view)) = self.previous.clone() {
                    self.switch(id, Some(view), None);
                }
            }
            LauncherAction::Open => self.submit(None),
            navigation => self.launcher_navigation(navigation, None),
        }
        self.ctx.request_repaint();
    }

    fn launcher_navigation(
        &mut self,
        navigation: LauncherAction,
        reply: Option<oneshot::Sender<Response>>,
    ) {
        #[cfg(windows)]
        if matches!(
            &navigation,
            LauncherAction::Browse(_)
                | LauncherAction::Choices(ChoiceRequest {
                    action: ChoiceAction::Native,
                    ..
                })
        ) {
            let result =
                self.launcher
                    .start_dialog(&navigation, &self.ctx, self.owner, self.store.clone());
            match result {
                Ok(pending) => {
                    self.pending = Some(pending);
                    if let Some(reply) = reply {
                        let _ = reply.send(Response::Snapshot(self.snapshot()));
                    }
                }
                Err(error) => {
                    if let Some(reply) = reply {
                        let _ = reply.send(Self::load_error(&error));
                    } else {
                        self.notice = Some(error.to_string());
                    }
                }
            }
            self.ctx.request_repaint();
            return;
        }
        if let LauncherAction::Choices(request) = &navigation
            && self.launcher.picker_kind() == Some(LauncherPicker::Pulls)
            && matches!(request.action, ChoiceAction::Open | ChoiceAction::Choose)
        {
            match self.launcher.prepare_pull(request) {
                Ok(()) => self.submit(reply),
                Err(error) => {
                    if let Some(reply) = reply {
                        let _ = reply.send(Self::load_error(&error));
                    } else {
                        self.notice = Some(error.to_string());
                    }
                }
            }
            return;
        }
        let launcher = self.launcher.clone();
        let store = self.store.clone();
        self.pending = Some(PendingScreen::start(
            self.ctx.clone(),
            "Loading choices…",
            reply,
            move || launcher.navigate(&store, navigation),
        ));
        self.ctx.request_repaint();
    }

    fn switch(
        &mut self,
        id: SessionId,
        view: Option<ViewId>,
        reply: Option<oneshot::Sender<Response>>,
    ) {
        let store = self.store.clone();
        self.pending = Some(PendingScreen::start(
            self.ctx.clone(),
            "Opening review…",
            reply,
            move || {
                let view = match view {
                    Some(view) => view,
                    None => SessionLauncherState::resolve_default_view(&store, &id)?,
                };
                Ok(Screen::Review(Box::new(ReviewWindowState::load(
                    store, id, view,
                )?)))
            },
        ));
        self.ctx.request_repaint();
    }

    fn finish_picker(
        &mut self,
        show_error: bool,
        finish: impl FnOnce(&mut AttachedReviewSession) -> Result<(), OperationError>,
    ) -> Response {
        let Some(active) = &mut self.active else {
            return Response::error(Kind::NoReviewAttached, "no review attached");
        };
        match finish(active) {
            Ok(()) => {
                self.follow_file_tab();
                Response::Snapshot(self.snapshot())
            }
            Err(error) => {
                if show_error {
                    self.show_picker_error(error.to_string());
                }
                ReviewWindowState::rpc_error(&error)
            }
        }
    }

    fn install_comparison(&mut self, picker: Box<super::ComparePicker>) -> Response {
        self.compare.picker = Some(picker);
        self.compare.error = None;
        self.notice = None;
        Response::Snapshot(self.snapshot())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "Handles every async background switch screen result in one match"
    )]
    fn finish_switch(&mut self) {
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        let result = match pending.result.try_recv() {
            Ok(result) => result,
            Err(oneshot::error::TryRecvError::Empty) => {
                self.pending = Some(pending);
                return;
            }
            Err(error) => Err(error.into()),
        };
        let response = match result {
            Ok(Screen::Java(ready)) => self.finish_picker(pending.reply.is_none(), |active| {
                active.state.finish_java(*ready)
            }),
            Ok(Screen::Definitions(picker, revision)) => self
                .finish_picker(pending.reply.is_none(), |active| {
                    active.finish_definitions(*picker, revision)
                }),
            Ok(Screen::Browse(picker)) => self.finish_picker(pending.reply.is_none(), |active| {
                active.finish_browser(picker)
            }),
            Ok(Screen::Export(report, copy)) => {
                let ctx = self.ctx.clone();
                self.finish_picker(pending.reply.is_none(), |active| {
                    active.finish_export(&ctx, *report, copy)
                })
            }
            Ok(Screen::Links(picker, revision)) => {
                self.finish_picker(pending.reply.is_none(), |active| {
                    active.state.require_view(revision)?;
                    active.picker = Some(ReviewPicker::Links(picker));
                    Ok(())
                })
            }
            Ok(Screen::Preview(report, revision)) => self
                .finish_picker(pending.reply.is_none(), |active| {
                    active.finish_preview(report, revision)
                }),
            Ok(Screen::Search(picker)) => self.finish_picker(pending.reply.is_none(), |active| {
                active.finish_search(picker)
            }),
            Ok(Screen::Checks(picker)) => self.finish_picker(pending.reply.is_none(), |active| {
                active.finish_checks(*picker)
            }),
            Ok(_) if self.dirty() => Response::error(Kind::InvalidInput, Self::DIRTY_HINT),
            Ok(Screen::Batch(form, picker)) => {
                self.launcher.form = *form;
                self.launcher.picker = None;
                self.install_comparison(picker)
            }
            Ok(Screen::Compare(picker)) => self.install_comparison(picker),
            Ok(Screen::Methods(methods)) => match self.compare.install_methods(methods) {
                Ok(()) => Response::Snapshot(self.snapshot()),
                Err(error) => Self::load_error(&error),
            },
            Ok(Screen::Variants(viewer)) => match self.compare.install_variants(viewer) {
                Ok(()) => Response::Snapshot(self.snapshot()),
                Err(error) => Self::load_error(&error),
            },
            Ok(Screen::Review(review)) => {
                self.compare.dismiss();
                if let Some(previous) = self.active.take() {
                    let prev_id = previous.state.session.session_id.clone();
                    self.previous = Some((prev_id.clone(), previous.state.view.view_id.clone()));
                    self.open_reviews.insert(prev_id, previous);
                }
                let session_id = review.session.session_id.clone();
                self.open_reviews.remove(&session_id);
                let mut attached = AttachedReviewSession::attach(*review, &self.ctx);
                if pending.reply.is_some() {
                    self.active = Some(attached);
                    self.open_attached_reader();
                    self.notice = None;
                } else if let TeamyGitRoute::ReviewFile {
                    session_id: active_id,
                    path,
                } = self.tabs.active().clone()
                    && active_id == session_id
                {
                    if let Err(error) = attached.state.select_file(path, None) {
                        self.notice = Some(error.to_string());
                    }
                    self.active = Some(attached);
                } else {
                    let already_viewing = self.tabs.active().session_id() == Some(&session_id);
                    let section =
                        TeamyGitReviewSection::for_layout(attached.state.view.explorer_layout);
                    self.active = Some(attached);
                    if !already_viewing {
                        self.tabs
                            .open_kept(TeamyGitRoute::review_section(session_id, section));
                    }
                    self.notice = None;
                }
                self.launcher.picker = None;
                self.launcher.form.session_id.clear();
                Response::Snapshot(self.snapshot())
            }
            Ok(Screen::Launcher(launcher)) => {
                if let Some(active) = self.active.take() {
                    let prev_id = active.state.session.session_id.clone();
                    self.previous = Some((prev_id.clone(), active.state.view.view_id.clone()));
                    self.open_reviews.insert(prev_id, active);
                }
                let next_route = if launcher.picker.is_some()
                    || launcher.form.mode != LauncherMode::Commits
                    || !launcher.form.repo_path.is_empty()
                    || !launcher.form.base_folder.is_empty()
                    || !launcher.form.base_jar.is_empty()
                    || !launcher.form.github_url.is_empty()
                {
                    TeamyGitRoute::CreateReview(launcher.form.mode)
                } else {
                    match self.tabs.active() {
                        TeamyGitRoute::Home
                        | TeamyGitRoute::CreateReview(_)
                        | TeamyGitRoute::Reviews
                        | TeamyGitRoute::ReposActivity
                        | TeamyGitRoute::Workspace
                        | TeamyGitRoute::Hotkeys
                        | TeamyGitRoute::Themes
                        | TeamyGitRoute::Theme { .. } => self.tabs.active().clone(),
                        TeamyGitRoute::Review { .. } | TeamyGitRoute::ReviewFile { .. } => {
                            TeamyGitRoute::CreateReview(launcher.form.mode)
                        }
                    }
                };
                self.launcher = *launcher;
                self.tabs.open_kept(next_route);
                self.notice = None;
                Response::Snapshot(self.snapshot())
            }
            Err(error) => {
                if pending.reply.is_none() {
                    self.show_picker_error(error.to_string());
                }
                Self::load_error(&error)
            }
        };
        if let Some(reply) = pending.reply {
            let _ = reply.send(response);
        }
    }
}
