use super::ChangedFiles;
use super::DraftPreview;
use super::MarkdownClick;
use super::PickerAction;
use super::ReviewBody;
use super::ReviewPicker;
use super::ReviewWindowState;
use super::SearchPicker;
use super::StoreChangeWatcher;
use super::TreeBrowser;
use super::UiAction;
use super::markdown_panes;
use super::teamy_git_route::TeamyGitRoute;
use super::theme;
use crate::domain::DiffSide;
use crate::domain::ExplorerAction;
use crate::domain::ExplorerFocus;
use crate::domain::ExplorerRowAction;
use crate::domain::JarKind;
use crate::domain::LayoutUpdate;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::SourceTarget;
use crate::domain::TabAction;
use crate::operations::DefinitionCache;
use crate::operations::OperationError;
use crate::window_ipc::BrowseAction;
use crate::window_ipc::CheckAction;
use crate::window_ipc::DefinitionAction;
use crate::window_ipc::ExportAction;
use crate::window_ipc::FindAction;
use crate::window_ipc::LinkAction;
use crate::window_ipc::MethodAction;
use crate::window_ipc::SearchAction;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use eframe::egui::CentralPanel;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Margin;
use eframe::egui::Panel;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::{self};
use std::mem;
use std::sync::Arc;
use std::sync::Mutex;
use teamy_git_review::hotkeys::ActionId;
use tokio::sync::mpsc;

#[derive(Debug)]
pub struct AttachedReviewSession {
    pub(super) state: ReviewWindowState,
    pub(super) ctx: Context,
    pub(super) game_tests: Option<super::game_test_panel::GameTestPanel>,
    save_requested: bool,
    pub(super) sfm_definition: super::sfm_definition_pane::SfmDefinitionPane,
    pub(super) explorer: ChangedFiles,
    pub(super) picker: Option<ReviewPicker>,
    pub(super) last_browser: Option<Box<TreeBrowser>>,
    pub(super) last_search: Option<Box<SearchPicker>>,
    pub(super) definitions: Arc<Mutex<DefinitionCache>>,
    pub(super) picker_action: Option<PickerAction>,
    pub(super) watcher_rx: mpsc::Receiver<()>,
    pub(super) _watcher: StoreChangeWatcher,
}
impl AttachedReviewSession {
    pub(super) fn attach(state: ReviewWindowState, ctx: &Context) -> Self {
        let (tx, watcher_rx) = mpsc::channel(1);
        let repaint = ctx.clone();
        let watcher = StoreChangeWatcher::start(
            state.store.session_file_path(&state.session.session_id),
            state
                .store
                .view_file_path(&state.session.session_id, &state.view.view_id),
            tx,
            Arc::new(move || repaint.request_repaint()),
        );
        Self {
            state,
            ctx: ctx.clone(),
            game_tests: None,
            explorer: ChangedFiles::default(),
            save_requested: false,
            sfm_definition: super::sfm_definition_pane::SfmDefinitionPane::default(),
            picker: None,
            picker_action: None,
            definitions: Arc::default(),
            last_search: None,
            last_browser: None,
            watcher_rx,
            _watcher: watcher,
        }
    }

    /// Live review with its saved Explorer and draft split; tabs live in `PortalShell`'s left rail.
    pub(super) fn show_reader(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
        commands: &mut bool,
        compare: &mut bool,
    ) -> Option<ShellTabOpen<TeamyGitRoute>> {
        if theme::compact(ui)
            && let Some(path) = self.state.view.selected_file.as_ref()
        {
            ui.horizontal(|ui| super::file_title::file_title(ui, Some(self), path, notice));
        }
        Frame::NONE
            .inner_margin(Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if theme::compact(ui) || ui.available_width() < 760. {
                        ui.spacing_mut().item_spacing.x = 4.;
                        ui.spacing_mut().button_padding.x = 6.;
                    }
                    if ui
                        .selectable_label(self.state.view.explorer_visible, "Explorer")
                        .on_hover_text(super::keybinding::hint(
                            ui,
                            UiAction::ToggleExplorer,
                            "Toggle Explorer",
                        ))
                        .clicked()
                    {
                        self.action(UiAction::ToggleExplorer, notice);
                    }
                    if let Some(path) = self.show_file_header_actions(ui, notice, commands, compare)
                        && let Err(error) = self.state.select_file(path, None)
                    {
                        *notice = Some(error.to_string());
                    }
                });
            });
        ui.separator();
        self.show_content(ui, notice, true)
    }

    /// Compute the next or previous changed file in the current review order
    /// without mutating view state so shell tab navigation owns the transition.
    #[must_use]
    pub(super) fn adjacent_changed_file(&self, forward: bool) -> Option<RepoRelativePath> {
        let len = self.state.matching_files.len();
        if len == 0 {
            return None;
        }
        let sort = self.state.view.explorer_sort;
        let position = match self.state.view.selected_file.as_ref() {
            None => Err(0),
            Some(path) => {
                if let Some(exact) = self
                    .state
                    .matching_files
                    .iter()
                    .position(|&i| &self.state.files[i].path == path)
                {
                    Ok(exact)
                } else if let Some(current) = self.state.current_file() {
                    self.state.matching_files.binary_search_by(|&i| {
                        let item = &self.state.files[i];
                        sort.rank(item.change_kind)
                            .cmp(&sort.rank(current.change_kind))
                            .then_with(|| item.path.cmp(&current.path))
                    })
                } else {
                    Err(0)
                }
            }
        };
        let next = match (forward, position) {
            (true, Ok(i)) => (i + 1) % len,
            (true, Err(i)) => i % len,
            (false, Ok(i) | Err(i)) => i.checked_sub(1).unwrap_or(len - 1),
        };
        Some(
            self.state.files[self.state.matching_files[next]]
                .path
                .clone(),
        )
    }

    /// Full-width single-file diff reader hosted inside a Portal Shell tab
    /// (`TeamyGitRoute::ReviewFile`), with no duplicate inner file tabs or explorer rail.
    pub(super) fn show_file_reader(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        let _ = self.show_content(ui, notice, false);
    }

    fn show_content(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
        with_explorer: bool,
    ) -> Option<ShellTabOpen<TeamyGitRoute>> {
        let palette = theme::palette(ui);
        Self::show_toolbar_notice(
            ui,
            notice,
            self.state.selection_error.as_deref(),
            self.state.view.drafts_visible,
        );
        self.state.show_find(ui, notice);
        let shell_open = if with_explorer {
            self.side_panels(ui, notice)
        } else {
            if self.state.view.drafts_visible {
                let max_width = (ui.available_width() * 0.45).max(240.0);
                Panel::right("inline-file-drafts")
                    .resizable(true)
                    .default_size(300.0)
                    .min_size(220.0)
                    .max_size(max_width)
                    .frame(
                        Frame::new()
                            .fill(palette.canvas_color())
                            .inner_margin(Margin::symmetric(16, 12)),
                    )
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("inline-file-drafts-scroll")
                            .show(ui, |ui| self.comments(ui, notice));
                    });
            }
            None
        };
        self.show_sfm_definition(ui, notice);
        // Let the editor consume the current input frame before committing it.
        if mem::take(&mut self.save_requested) && ui.is_enabled() {
            self.action(UiAction::SaveDraft, notice);
        }
        let narrow = ui.available_width() < 470.0;
        let pane_bottom = ui.available_rect_before_wrap().bottom();
        Panel::top("file-diff-controls")
            .frame(
                Frame::new()
                    .fill(palette.canvas_color())
                    .inner_margin(Margin::symmetric(if narrow { 10 } else { 18 }, 6)),
            )
            .show(ui, |ui| {
                self.show_file_diff_controls(ui, notice);
                if let Some(action) = self.state.class_controls(ui) {
                    self.picker_action = Some(action);
                }
                // egui clips a top panel to its previous height. When a narrower
                // pane adds a row, finish measuring before painting or capturing.
                let bottom = ui.min_rect().bottom();
                if bottom > ui.clip_rect().bottom() && bottom <= pane_bottom {
                    ui.ctx().request_discard("fit wrapped diff controls");
                }
            });
        let click = CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.canvas_color())
                    .inner_margin(Margin::symmetric(
                        if narrow { 8 } else { 20 },
                        if narrow { 8 } else { 14 },
                    )),
            )
            .show(ui, |ui| ReviewBody::show(ui, &mut self.state))
            .inner;
        self.apply_markdown_click(click, notice);
        shell_open
    }

    pub(super) fn apply_markdown_click(
        &mut self,
        click: Option<MarkdownClick>,
        notice: &mut Option<String>,
    ) {
        match click {
            Some(MarkdownClick::Link(number)) => {
                self.picker_action = Some(PickerAction::Links(LinkAction::Follow {
                    number,
                    expected_view_revision: self.state.view.view_revision,
                    repo: None,
                }));
            }
            Some(MarkdownClick::Resize(percent)) => {
                let update = LayoutUpdate {
                    source_percent: Some(percent),
                    ..LayoutUpdate::default()
                };
                if let Err(e) = self.state.set_layout(update, self.state.view.view_revision) {
                    *notice = Some(e.to_string());
                }
            }
            Some(MarkdownClick::Deletion(line)) => {
                if let Err(error) = self
                    .state
                    .reveal_source(SourceTarget::Base(line), self.state.view.view_revision)
                {
                    *notice = Some(error.to_string());
                }
            }
            None => {}
        }
    }

    /// Review Overview section rendered inside the Resource workspace.
    pub(super) fn show_overview(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
        open_section: &mut Option<super::teamy_git_review_section::TeamyGitReviewSection>,
    ) {
        let palette = theme::palette(ui);
        let progress = self.state.review_progress();
        let draft_count = self.state.session.drafts.len();
        egui::ScrollArea::vertical()
            .id_salt("review-overview")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Self::show_toolbar_notice(ui, notice, self.state.selection_error.as_deref(), true);
                Frame::new()
                    .fill(palette.subtle_card_color())
                    .stroke(egui::Stroke::new(1.0, palette.line_color()))
                    .corner_radius(8)
                    .inner_margin(Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        ui.strong("Essentials");
                        ui.add_space(6.0);
                        egui::Grid::new("review-essentials-grid")
                            .num_columns(2)
                            .spacing([18.0, 6.0])
                            .show(ui, |ui| {
                                ui.weak("Session ID");
                                ui.monospace(self.state.session.session_id.as_str());
                                ui.end_row();

                                ui.weak("View");
                                ui.monospace(self.state.view.view_id.as_str());
                                ui.end_row();

                                ui.weak("Repository / source");
                                ui.label(&self.state.session.source.repo_path);
                                ui.end_row();

                                ui.weak("Merge base");
                                ui.monospace(self.state.session.comparison.merge_base.as_str());
                                ui.end_row();

                                ui.weak("Head");
                                ui.monospace(self.state.session.comparison.head.as_str());
                                ui.end_row();

                                ui.weak("Progress");
                                ui.label(format!(
                                    "{} of {} files reviewed · {} local drafts",
                                    progress.reviewed_count, progress.file_count, draft_count
                                ));
                                ui.end_row();
                            });
                    });
                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    if theme::primary(ui, "Open change list", true).clicked() {
                        *open_section = Some(
                            super::teamy_git_review_section::TeamyGitReviewSection::ChangeList,
                        );
                    }
                    if ui.button("Open change tree").clicked() {
                        *open_section = Some(
                            super::teamy_git_review_section::TeamyGitReviewSection::ChangeTree,
                        );
                    }
                    if ui.button(format!("Local drafts ({draft_count})")).clicked() {
                        *open_section =
                            Some(super::teamy_git_review_section::TeamyGitReviewSection::Drafts);
                    }
                    if ui
                        .button(super::keybinding::hint(
                            ui,
                            UiAction::ReviewChecks,
                            "Run checks",
                        ))
                        .clicked()
                    {
                        self.action(UiAction::ReviewChecks, notice);
                    }
                    if ui.button("Reload saved state").clicked() {
                        self.action(UiAction::ReloadFromStore, notice);
                    }
                });
            });
    }

    /// Full-width Review Drafts section rendered when `Drafts` is selected in Resource nav.
    pub(super) fn show_drafts_section(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        if mem::take(&mut self.save_requested) && ui.is_enabled() {
            self.action(UiAction::SaveDraft, notice);
        }
        egui::ScrollArea::vertical()
            .id_salt("review-drafts-section")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Self::show_toolbar_notice(ui, notice, self.state.selection_error.as_deref(), true);
                self.comments(ui, notice);
            });
    }

    /// Review Checks section rendered when `Checks` is selected in Resource nav.
    pub(super) fn show_checks_section(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        let palette = theme::palette(ui);
        egui::ScrollArea::vertical()
            .id_salt("review-checks-section")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Self::show_toolbar_notice(ui, notice, self.state.selection_error.as_deref(), true);
                Frame::new()
                    .fill(palette.subtle_card_color())
                    .stroke(egui::Stroke::new(1.0, palette.line_color()))
                    .corner_radius(8)
                    .inner_margin(Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        ui.label(theme::title("Review checks", 18.0));
                        ui.add_space(4.0);
                        ui.label(theme::secondary(format!(
                            "Scan {} filtered changed files for review questions and risk checks.",
                            self.state.matching_files.len()
                        )));
                        ui.add_space(10.0);
                        if theme::primary(
                            ui,
                            &super::keybinding::hint(ui, UiAction::ReviewChecks, "Open checks"),
                            true,
                        )
                        .clicked()
                        {
                            self.action(UiAction::ReviewChecks, notice);
                        }
                    });
            });
    }
    /// An IPC action or a store reload can replace the document underneath
    /// a modal. Link numbers index the old document and cannot be reused.
    pub(super) fn update_state<T>(
        &mut self,
        update: impl FnOnce(&mut ReviewWindowState) -> T,
    ) -> T {
        if self.picker.is_none() {
            return update(&mut self.state);
        }
        let comparison = self.state.session.comparison.clone();
        let path = self.state.view.selected_file.clone();
        let mode = self.state.view.render_mode;
        let result = update(&mut self.state);
        let changed_page =
            path != self.state.view.selected_file || mode != self.state.view.render_mode;
        let stale_export = matches!(&self.picker, Some(ReviewPicker::Export(preview)) if !preview.is_current(&self.state));
        if stale_export
            || comparison != self.state.session.comparison
            || (changed_page
                && matches!(
                    self.picker,
                    Some(
                        ReviewPicker::Links(_)
                            | ReviewPicker::Preview(_)
                            | ReviewPicker::Methods(_)
                    )
                ))
        {
            self.picker = None;
        }
        result
    }

    pub(super) fn poll(
        &mut self,
        ctx: &Context,
        notice: &mut Option<String>,
        actions: &[ActionId],
    ) {
        let mut reloaded = false;
        while self.watcher_rx.try_recv().is_ok() {
            reloaded = true;
        }
        if reloaded {
            self.action(UiAction::ReloadFromStore, notice);
        }
        for &id in actions {
            if id == ActionId::Comment
                && self.state.active_selection.is_some()
                && !self.state.editor.dirty
            {
                self.start_comment(notice);
            }
            let ActionId::Reader(action) = id else {
                continue;
            };
            if action == UiAction::SaveDraft {
                self.save_requested = true;
            } else if matches!(action, UiAction::Back | UiAction::Forward)
                && self
                    .sfm_definition
                    .navigate_focused(ctx, action == UiAction::Forward)
            {
            } else if action == UiAction::GoToDefinition
                && let Some(result) = self.sfm_definition.jump_from_preview(ctx)
            {
                if let Err(error) = result {
                    *notice = Some(error);
                }
            } else {
                self.action(action, notice);
            }
        }
    }
    #[expect(
        clippy::too_many_lines,
        reason = "Dispatches every UiAction variant in one flat match"
    )]
    pub(super) fn action(&mut self, action: UiAction, notice: &mut Option<String>) {
        let state = &mut self.state;
        let result = match action {
            UiAction::CopyFullPath | UiAction::CopyRelativePath => {
                self.copy_review_path(action, notice);
                return;
            }
            UiAction::GameTests => {
                self.show_game_tests(notice);
                return;
            }
            UiAction::ZoomIn | UiAction::ZoomOut | UiAction::ResetZoom => {
                super::content_zoom::request(&self.ctx, action);
                return;
            }
            UiAction::SaveDraft => {
                if state.editor.dirty
                    && !state.editor.is_conflict
                    && let Err(error) = state.save_draft()
                    && state.editor.notice.is_none()
                {
                    *notice = Some(error.to_string());
                }
                return;
            }
            UiAction::FindText => state.find(FindAction::Prompt),
            UiAction::NextMatch | UiAction::PreviousMatch => {
                state.find(if state.find_bar.is_none() {
                    FindAction::Prompt
                } else if action == UiAction::NextMatch {
                    FindAction::Next
                } else {
                    FindAction::Previous
                })
            }
            UiAction::SearchFiles
            | UiAction::BrowseHead
            | UiAction::ReviewChecks
            | UiAction::ExportDrafts
            | UiAction::ShowLinks
            | UiAction::FileOutline
            | UiAction::FindSymbol
            | UiAction::GoToDefinition => {
                if matches!(action, UiAction::GoToDefinition) && self.pin_sfm_definition() {
                    return;
                }
                self.picker_action = Some(self.open_picker(action));
                return;
            }
            UiAction::Back | UiAction::Forward => {
                state.navigate(action == UiAction::Forward, state.view.view_revision)
            }
            UiAction::ToggleReviewed => state.toggle_reviewed(),
            UiAction::MarkReviewedAndAdvance => state.mark_reviewed_and_advance(),
            UiAction::CloseTab => state.tab(TabAction::Close(None), state.view.view_revision),
            UiAction::CloseAllTabs => state.tab(TabAction::CloseAll, state.view.view_revision),
            UiAction::NextTab => state.tab(TabAction::Next, state.view.view_revision),
            UiAction::PreviousTab => state.tab(TabAction::Previous, state.view.view_revision),
            UiAction::ToggleSplit | UiAction::ToggleContext | UiAction::ToggleWrap => {
                state.toggle_diff(action)
            }
            UiAction::GoToLine => {
                if state.source_position().is_some() || state.can_preview_markdown() {
                    state.navigator.prompt();
                } else {
                    *notice = Some("Open a text file to go to a line.".into());
                }
                return;
            }
            UiAction::NextChange => {
                state.reveal_source(SourceTarget::Next, state.view.view_revision)
            }
            UiAction::PreviousChange => {
                state.reveal_source(SourceTarget::Previous, state.view.view_revision)
            }
            UiAction::FocusExplorer => state.focus_explorer(
                ExplorerFocus::Action(ExplorerRowAction::Current),
                state.view.view_revision,
            ),
            UiAction::FindFile => self.find_file(),
            UiAction::ToggleTree => state.configure_explorer(
                ExplorerAction::Layout(state.view.explorer_layout.toggled()),
                state.view.view_revision,
            ),
            UiAction::RevealFile => {
                state.configure_explorer(ExplorerAction::Reveal, state.view.view_revision)
            }
            UiAction::ToggleExplorer => {
                state.set_explorer_visible(!state.view.explorer_visible, None)
            }
            UiAction::ToggleDrafts => state.set_drafts_visible(!state.view.drafts_visible, None),
            UiAction::ToggleRenderMode | UiAction::ToggleMarkdownSplit => {
                if !state.can_preview_markdown() {
                    return;
                }
                let mode = markdown_panes::alternate(
                    state.view.render_mode,
                    action == UiAction::ToggleMarkdownSplit,
                );
                state.set_render_mode(mode, None)
            }
            UiAction::NextChangedFile | UiAction::PreviousChangedFile => {
                return state.step_changed_file(action == UiAction::NextChangedFile);
            }
            UiAction::ReloadFromStore => {
                if let Err(e) = self.update_state(ReviewWindowState::reload_from_store) {
                    *notice = Some(e.to_string());
                }
                return;
            }
        };
        if let Err(e) = result {
            *notice = Some(e.to_string());
        }
    }
    fn find_file(&mut self) -> Result<(), OperationError> {
        self.state.cursor.clear();
        if !self.state.view.explorer_visible {
            self.state.set_explorer_visible(true, None)?;
        }
        self.explorer.focus = true;
        Ok(())
    }

    fn open_picker(&self, action: UiAction) -> PickerAction {
        match action {
            UiAction::BrowseHead => PickerAction::Browse(BrowseAction::Resume),
            UiAction::SearchFiles => PickerAction::Search(SearchAction::Prompt),
            UiAction::ReviewChecks => PickerAction::Checks(CheckAction::open()),
            UiAction::ExportDrafts => PickerAction::Export(ExportAction::Show {
                expected_session_revision: Some(self.state.session.session_revision),
                include_quotes: false,
                include_stale: false,
            }),
            UiAction::ShowLinks => PickerAction::Links(LinkAction::Show {
                headings: false,
                query: String::new(),
            }),
            UiAction::FileOutline if self.state.class_display().is_some() => {
                PickerAction::Methods(MethodAction::open())
            }
            UiAction::FileOutline if self.state.markdown().is_some() => {
                PickerAction::Links(LinkAction::Show {
                    headings: true,
                    query: String::new(),
                })
            }
            UiAction::FileOutline => PickerAction::Definition(DefinitionAction::Outline),
            UiAction::GoToDefinition => PickerAction::Definition(self.state.current_definition()),
            UiAction::FindSymbol => PickerAction::Definition(DefinitionAction::Prompt),
            _ => unreachable!("only picker actions are dispatched here"),
        }
    }

    pub(super) fn comments(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        ui.horizontal(|ui| {
            let title = if ui.available_width() < 196. {
                "Drafts"
            } else {
                "Local drafts"
            };
            ui.label(theme::title(title, 18.));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can_export = !self.state.draft_groups.is_empty() && !self.state.editor.dirty;
                if ui
                    .add_enabled(can_export, egui::Button::new("Export…"))
                    .on_hover_text(super::keybinding::hint(
                        ui,
                        super::UiAction::ExportDrafts,
                        "Export drafts as Markdown",
                    ))
                    .on_disabled_hover_text(if self.state.editor.dirty {
                        "Save or discard edits before export."
                    } else {
                        "Save a draft first."
                    })
                    .clicked()
                {
                    self.action(UiAction::ExportDrafts, notice);
                }
            });
        });
        if let Some(message) = &self.state.selection_error {
            ui.colored_label(ui.visuals().warn_fg_color, message);
            if self.state.view.render_mode == RenderMode::RenderedMarkdown
                && ui.button("Switch to Plain Source").clicked()
            {
                self.action(UiAction::ToggleRenderMode, notice);
            }
        }
        if self.state.editor.pending_anchor.is_some() {
            self.editor(ui, notice);
        } else if let Some(anchor) = &self.state.active_selection {
            if anchor.side == DiffSide::Base {
                ui.label(theme::secondary("Base selection"));
            }
            ui.label(egui::RichText::new(&anchor.rendered_quote).italics());
            if ui
                .add_enabled(
                    !self.state.editor.dirty,
                    egui::Button::new("Comment on selection"),
                )
                .clicked()
            {
                self.state.editor.start_new(anchor.clone());
            }
        } else {
            let generated = self.state.document.as_ref().is_some_and(|doc| {
                doc.class.is_some()
                    || doc
                        .jar
                        .as_ref()
                        .is_some_and(|jar| jar.kind == JarKind::ArchiveMetadata)
            });
            ui.label(theme::secondary(if generated {
                "This view is generated. Select text in an original resource to comment."
            } else {
                "Select text and choose Comment to start a draft."
            }));
        }
        let active = self.state.editor.draft_id.as_ref();
        let selected = self.state.view.selected_file.as_ref();
        let groups = &self.state.draft_groups;
        if groups.is_empty() && self.state.editor.pending_anchor.is_none() {
            ui.add_space(14.);
            ui.separator();
            ui.label(theme::secondary(
                "No saved drafts yet. Comments stay on this device.",
            ));
        }
        let mut chosen = None;
        ui.add_enabled_ui(!self.state.editor.dirty, |ui| {
            if let Some(path) = selected
                && let Some(group) = groups.get(path)
            {
                chosen = DraftPreview::group(ui, path, group, active, true);
            }
            for (path, group) in groups {
                if Some(path) != selected
                    && let Some(id) = DraftPreview::group(ui, path, group, active, false)
                {
                    chosen = Some(id);
                }
            }
        });
        if let Some(id) = chosen
            && let Err(e) = self.state.open_draft_in_editor(id)
        {
            *notice = Some(e.to_string());
        }
    }
    fn editor(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        let editor = &mut self.state.editor;
        ui.separator();
        if let Some(anchor) = &editor.pending_anchor {
            let name = format!("{:?}  ·  {}", anchor.side, anchor.path.file_name());
            ui.add(egui::Label::new(theme::title(name, 15.)).truncate())
                .on_hover_text(anchor.path.as_str());
            ui.add(egui::Label::new(theme::secondary(&anchor.rendered_quote).italics()).truncate())
                .on_hover_text(&anchor.rendered_quote);
        }
        let response = ui.add(
            TextEdit::multiline(&mut editor.body)
                .id_salt((
                    "draft-body",
                    &editor.draft_id,
                    editor
                        .pending_anchor
                        .as_ref()
                        .map(|anchor| (anchor.side, &anchor.blob_id, anchor.byte_range)),
                ))
                .hint_text("Write a local comment…")
                .desired_width(f32::INFINITY)
                .desired_rows(5),
        );
        if editor.focus {
            response.request_focus();
            response.scroll_to_me(None);
            editor.focus = false;
        }
        if response.changed() {
            editor.changed();
        }
        if let Some(message) = &editor.notice {
            let palette = theme::palette(ui);
            ui.colored_label(
                if editor.dirty {
                    palette.warning_color()
                } else {
                    palette.accent_color()
                },
                message,
            );
        } else if editor.dirty {
            ui.label(theme::secondary(
                "Unsaved · Choose Save draft to keep these edits",
            ));
        }
        if editor.is_conflict {
            if ui.button("Reload latest").clicked()
                && let Err(e) = self.state.reload_editor()
            {
                *notice = Some(e.to_string());
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            let save = ui
                .add_enabled(self.state.editor.dirty, egui::Button::new("Save draft"))
                .on_hover_text(super::keybinding::hint(
                    ui,
                    super::UiAction::SaveDraft,
                    "Save locally",
                ))
                .clicked();
            if save {
                self.action(UiAction::SaveDraft, notice);
            }
            if ui
                .button(if self.state.editor.dirty {
                    "Discard edit"
                } else {
                    "Close"
                })
                .clicked()
            {
                self.state.discard();
            }
            if let Some(id) = self.state.editor.draft_id.clone()
                && ui
                    .add_enabled(!self.state.editor.dirty, egui::Button::new("Delete draft"))
                    .clicked()
                && let Err(e) = self.state.delete_draft(id)
            {
                *notice = Some(e.to_string());
            }
        });
    }
}
