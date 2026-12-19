use super::ChangedFiles;
use super::DraftPreview;
use super::KeybindingTable;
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
use super::theme;
use crate::domain::DiffSide;
use crate::domain::ExplorerAction;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::SourceTarget;
use crate::domain::TabAction;
use crate::window_ipc::BrowseAction;
use crate::window_ipc::CheckAction;
use crate::window_ipc::DefinitionAction;
use crate::window_ipc::ExportAction;
use crate::window_ipc::FindAction;
use crate::window_ipc::LinkAction;
use crate::window_ipc::SearchAction;
use eframe::egui::CentralPanel;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Margin;
use eframe::egui::Panel;
use eframe::egui::ScrollArea;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::{self};
use std::mem;
use std::sync::Arc;
use tokio::sync::mpsc;

#[derive(Debug)]
pub struct AttachedReviewSession {
    pub(super) state: ReviewWindowState,
    save_requested: bool,
    pub(super) explorer: ChangedFiles,
    pub(super) picker: Option<ReviewPicker>,
    pub(super) last_browser: Option<Box<TreeBrowser>>,
    pub(super) last_search: Option<Box<SearchPicker>>,
    pub(super) picker_action: Option<PickerAction>,
    pub(super) last_painted_tab: Option<(RepoRelativePath, f32)>,
    pub(super) watcher_rx: mpsc::Receiver<()>,
    pub(super) _watcher: StoreChangeWatcher,
}
impl AttachedReviewSession {
    pub(super) fn attach(state: ReviewWindowState, ctx: &Context) -> Self {
        let (tx, watcher_rx) = mpsc::channel(1);
        let ctx = ctx.clone();
        let watcher = StoreChangeWatcher::start(
            state.store.session_file_path(&state.session.session_id),
            state
                .store
                .view_file_path(&state.session.session_id, &state.view.view_id),
            tx,
            Arc::new(move || ctx.request_repaint()),
        );
        Self {
            state,
            explorer: ChangedFiles::default(),
            save_requested: false,
            picker: None,
            picker_action: None,
            last_search: None,
            last_browser: None,
            last_painted_tab: None,
            watcher_rx,
            _watcher: watcher,
        }
    }

    pub(super) fn show_reader(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
        commands: &mut bool,
        compare: &mut bool,
    ) -> bool {
        const MIN_READER: f32 = 386.;
        const MIN_DRAFTS: f32 = 200.;
        let mut sessions = false;
        Panel::top("toolbar")
            .frame(
                Frame::new()
                    .fill(theme::SURFACE)
                    .inner_margin(Margin::symmetric(14, 9)),
            )
            .show(ui, |ui| self.toolbar(ui, notice, &mut sessions));
        Panel::bottom("status")
            .frame(
                Frame::new()
                    .fill(theme::RAIL)
                    .inner_margin(Margin::symmetric(14, 2)),
            )
            .show(ui, |ui| self.status(ui, notice, commands, compare));
        self.state.show_find(ui, notice);
        let width = ui.available_width();
        if self.state.view.explorer_visible {
            // Keep room for the source controls and both diff columns when
            // the user opens a draft after resizing to a small window.
            let other = if self.state.view.drafts_visible {
                MIN_DRAFTS
            } else {
                0.
            };
            let limit = (width * 0.44).min(width - other - MIN_READER).max(162.);
            let search = Panel::left("explorer")
                .default_size((width * 0.24).clamp(206., 304.))
                .size_range(162. ..=limit)
                .frame(
                    Frame::new()
                        .fill(theme::RAIL)
                        .inner_margin(Margin::symmetric(12, 16)),
                )
                .resizable(true)
                .show(ui, |ui| self.explorer.show(ui, &mut self.state, notice))
                .inner;
            if search {
                self.action(UiAction::SearchFiles, notice);
            }
        }
        if self.state.view.drafts_visible {
            let available = ui.available_width();
            let limit = (available * 0.45)
                .min(available - MIN_READER)
                .max(MIN_DRAFTS);
            Panel::right("comments")
                .default_size(304.)
                .size_range(MIN_DRAFTS..=limit)
                .frame(
                    Frame::new()
                        .fill(theme::RAIL)
                        .inner_margin(Margin::symmetric(16, 16)),
                )
                .resizable(true)
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("drafts")
                        .show(ui, |ui| self.comments(ui, notice));
                });
        }
        // TextEdit must see any last keystrokes in the same input frame before saving.
        if mem::take(&mut self.save_requested) && ui.is_enabled() {
            self.action(UiAction::SaveDraft, notice);
        }
        let narrow = ui.available_width() < 470.;
        Panel::top("tabs")
            .frame(
                Frame::new()
                    .fill(theme::CANVAS)
                    .inner_margin(Margin::symmetric(if narrow { 10 } else { 18 }, 6)),
            )
            .show(ui, |ui| self.tabs(ui, notice));
        let click = CentralPanel::default()
            .frame(
                Frame::central_panel(ui.style()).inner_margin(Margin::symmetric(
                    if narrow { 8 } else { 20 },
                    if narrow { 8 } else { 14 },
                )),
            )
            .show(ui, |ui| ReviewBody::show(ui, &mut self.state))
            .inner;
        match click {
            Some(MarkdownClick::Link(number)) => {
                self.picker_action = Some(PickerAction::Links(LinkAction::Follow {
                    number,
                    expected_view_revision: self.state.view.view_revision,
                    repo: None,
                }));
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

        sessions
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
                    Some(ReviewPicker::Links(_) | ReviewPicker::Preview(_))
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
        allow_shortcuts: bool,
    ) {
        let mut reloaded = false;
        while self.watcher_rx.try_recv().is_ok() {
            reloaded = true;
        }
        if reloaded {
            self.action(UiAction::ReloadFromStore, notice);
        }
        if allow_shortcuts && self.picker.is_none() {
            self.shortcuts(ctx, notice);
        }
    }
    fn shortcuts(&mut self, ctx: &Context, notice: &mut Option<String>) {
        let focused = ctx.egui_wants_keyboard_input();
        let actions = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::PointerButton {
                        button: egui::PointerButton::Extra1,
                        pressed: true,
                        ..
                    } => Some(UiAction::Back),
                    egui::Event::PointerButton {
                        button: egui::PointerButton::Extra2,
                        pressed: true,
                        ..
                    } => Some(UiAction::Forward),
                    egui::Event::Key {
                        key,
                        modifiers,
                        pressed: true,
                        repeat: false,
                        ..
                    } => KeybindingTable::resolve(*key, *modifiers, focused),
                    _ => None,
                })
                .collect::<Vec<_>>()
        });
        for action in actions {
            if action == UiAction::SaveDraft {
                self.save_requested = true;
            } else {
                self.action(action, notice);
            }
        }
    }
    pub(super) fn action(&mut self, action: UiAction, notice: &mut Option<String>) {
        let state = &mut self.state;
        let result = match action {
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
                self.picker_action = Some(self.open_picker(action));
                return;
            }
            UiAction::Back | UiAction::Forward => {
                state.navigate(action == UiAction::Forward, state.view.view_revision)
            }
            UiAction::ToggleReviewed => state.toggle_reviewed(),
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
            UiAction::FindFile => {
                self.explorer.focus = true;
                if state.view.explorer_visible {
                    return;
                }
                state.set_explorer_visible(true, None)
            }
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

    fn comments(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        ui.horizontal(|ui| {
            ui.label(theme::title("Local drafts", 18.));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can_export = !self.state.draft_groups.is_empty() && !self.state.editor.dirty;
                if ui
                    .add_enabled(can_export, egui::Button::new("Export…"))
                    .on_hover_text("Export drafts as Markdown   Ctrl+Shift+X")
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
            ui.label(theme::secondary(
                "Select text and press Ctrl+Enter to comment.",
            ));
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
            ui.colored_label(
                if editor.dirty {
                    theme::WARNING
                } else {
                    theme::ACCENT
                },
                message,
            );
        } else if editor.dirty {
            ui.label(theme::secondary("Unsaved  ·  Ctrl+S to save"));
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
                .on_hover_text("Save locally   Ctrl+S")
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
