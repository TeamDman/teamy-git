use super::KeybindingTable;
use super::ReviewBody;
use super::ReviewGuiApp;
use super::ReviewWindowState;
use super::StoreChangeWatcher;
use super::UiAction;
use crate::domain::DraftStaleness;
use crate::domain::FileChangeKind;
use crate::domain::RenderMode;
use eframe::egui::CentralPanel;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Margin;
use eframe::egui::Panel;
use eframe::egui::ScrollArea;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::{self};
use std::sync::Arc;
use tokio::sync::mpsc;

#[derive(Debug)]
pub struct AttachedReviewSession {
    pub(super) state: ReviewWindowState,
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
            watcher_rx,
            _watcher: watcher,
        }
    }

    pub(super) fn show_reader(&mut self, ui: &mut Ui, notice: &mut Option<String>) -> bool {
        let mut sessions = false;
        Panel::top("toolbar").show(ui, |ui| self.toolbar(ui, notice, &mut sessions));
        if self.state.view.explorer_visible {
            Panel::left("explorer")
                .default_size(240.)
                .resizable(true)
                .show(ui, |ui| self.explorer(ui, notice));
        }
        Panel::right("comments")
            .default_size(310.)
            .resizable(true)
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("drafts")
                    .show(ui, |ui| self.comments(ui, notice));
            });
        CentralPanel::default()
            .frame(Frame::central_panel(ui.style()).inner_margin(Margin::symmetric(20, 14)))
            .show(ui, |ui| self.reader(ui));

        sessions
    }
    pub(super) fn poll(&mut self, ctx: &Context, notice: &mut Option<String>) {
        let mut reloaded = false;
        while self.watcher_rx.try_recv().is_ok() {
            reloaded = true;
        }
        if reloaded {
            self.action(UiAction::ReloadFromStore, notice);
        }
        self.shortcuts(ctx, notice);
    }
    fn shortcuts(&mut self, ctx: &Context, notice: &mut Option<String>) {
        let focused = ctx.egui_wants_keyboard_input();
        let actions = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|event| match event {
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
            self.action(action, notice);
        }
    }
    fn action(&mut self, action: UiAction, notice: &mut Option<String>) {
        let state = &mut self.state;
        let result = match action {
            UiAction::ToggleExplorer => {
                state.set_explorer_visible(!state.view.explorer_visible, None)
            }
            UiAction::ToggleRenderMode => state.set_render_mode(
                match state.view.render_mode {
                    RenderMode::PlainSource => RenderMode::RenderedMarkdown,
                    RenderMode::RenderedMarkdown => RenderMode::PlainSource,
                },
                None,
            ),
            UiAction::NextChangedFile | UiAction::PreviousChangedFile => {
                return state.step_changed_file(action == UiAction::NextChangedFile);
            }
            UiAction::ReloadFromStore => {
                if let Err(e) = state.reload_from_store() {
                    *notice = Some(e.to_string());
                }
                return;
            }
        };
        if let Err(e) = result {
            *notice = Some(e.to_string());
        }
    }
    fn toolbar(&mut self, ui: &mut Ui, notice: &mut Option<String>, sessions: &mut bool) {
        ui.horizontal_wrapped(|ui| {
            *sessions = ui
                .add_enabled(!self.state.editor.dirty, egui::Button::new("Sessions"))
                .on_disabled_hover_text(ReviewGuiApp::DIRTY_HINT)
                .clicked();
            for binding in KeybindingTable::default_bindings() {
                let label = match binding.action {
                    UiAction::ToggleExplorer => "Explorer",
                    UiAction::ToggleRenderMode => match self.state.view.render_mode {
                        RenderMode::PlainSource => "Show Markdown",
                        RenderMode::RenderedMarkdown => "Show source",
                    },
                    UiAction::NextChangedFile => "Next",
                    UiAction::PreviousChangedFile => "Previous",
                    UiAction::ReloadFromStore => "Reload",
                };
                if ui.button(label).on_hover_text(binding.label).clicked() {
                    self.action(binding.action, notice);
                }
            }
            ui.separator();
            ui.strong(format!(
                "{} / {}",
                self.state.session.session_id, self.state.view.view_id
            ));
            ui.weak(format!(
                "{}..{} · Read only",
                self.state.session.comparison.merge_base.short(),
                self.state.session.comparison.head.short(),
            ));
        });
        if !self.state.view.open_tabs.is_empty() {
            ui.horizontal_wrapped(|ui| {
                let mut chosen = None;
                for tab in &self.state.view.open_tabs {
                    let active = Some(tab) == self.state.view.selected_file.as_ref();
                    if ui.selectable_label(active, tab.as_str()).clicked() && !active {
                        chosen = Some(tab.clone());
                    }
                }
                if let Some(path) = chosen
                    && let Err(e) = self.state.select_file(path, None)
                {
                    *notice = Some(e.to_string());
                }
            });
        }
        if let Some(message) = notice.as_ref() {
            ui.colored_label(ui.visuals().warn_fg_color, message);
            if ui.button("Dismiss").clicked() {
                *notice = None;
            }
        }
    }
    fn explorer(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        ui.heading("Changed files");
        ui.separator();
        ScrollArea::vertical().show(ui, |ui| {
            let mut chosen = None;
            for file in &self.state.files {
                let selected = Some(&file.path) == self.state.view.selected_file.as_ref();
                let badge = match file.change_kind {
                    FileChangeKind::Added => "A",
                    FileChangeKind::Modified => "M",
                    FileChangeKind::Deleted => "D",
                    FileChangeKind::Renamed => "R",
                };
                let label = if file.anchorable {
                    format!("[{badge}] {}", file.path)
                } else {
                    format!("[{badge}] {} (read-only)", file.path)
                };
                if ui.selectable_label(selected, label).clicked() {
                    chosen = Some(file.path.clone());
                }
            }
            if let Some(path) = chosen
                && let Err(e) = self.state.select_file(path, None)
            {
                *notice = Some(e.to_string());
            }
        });
    }
    fn comments(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        ui.heading("Local drafts");
        if let Some(message) = &self.state.selection_error {
            ui.colored_label(ui.visuals().warn_fg_color, message);
            if self.state.view.render_mode == RenderMode::RenderedMarkdown
                && ui.button("Switch to Plain Source").clicked()
            {
                self.action(UiAction::ToggleRenderMode, notice);
            }
        }
        if let Some(anchor) = &self.state.active_selection {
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
            ui.weak("Select text in a passage to comment.");
        }
        if self.state.editor.pending_anchor.is_some() {
            self.editor(ui, notice);
        }
        ui.separator();
        ui.strong("This file");
        self.draft_list(ui, true, notice);
        ui.separator();
        ui.strong(format!(
            "Session drafts ({})",
            self.state.session.drafts.len()
        ));
        self.draft_list(ui, false, notice);
    }
    fn draft_list(&mut self, ui: &mut Ui, current: bool, notice: &mut Option<String>) {
        let mut chosen = None;
        for d in &self.state.session.drafts {
            if current && Some(&d.path) != self.state.view.selected_file.as_ref() {
                continue;
            }
            ui.horizontal_wrapped(|ui| {
                if d.staleness == DraftStaleness::Fresh {
                    ui.colored_label(ui.visuals().hyperlink_color, "Fresh");
                } else {
                    ui.colored_label(ui.visuals().warn_fg_color, "Stale");
                }
                if ui
                    .add_enabled(
                        !self.state.editor.dirty,
                        egui::Button::new(format!(
                            "{} · bytes {}–{}",
                            d.path, d.byte_range.start, d.byte_range.end
                        )),
                    )
                    .on_hover_text(d.draft_id.as_str())
                    .clicked()
                {
                    chosen = Some(d.draft_id.clone());
                }
            });
        }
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
            ui.strong(anchor.path.as_str());
            ui.weak(&anchor.rendered_quote);
        }
        if ui
            .add(
                TextEdit::multiline(&mut editor.body)
                    .id_salt((
                        "draft-body",
                        &editor.draft_id,
                        editor
                            .pending_anchor
                            .as_ref()
                            .map(|anchor| (&anchor.blob_id, anchor.byte_range)),
                    ))
                    .desired_rows(6),
            )
            .changed()
        {
            editor.dirty = true;
            if !editor.is_conflict {
                editor.notice = None;
            }
        }
        if let Some(message) = &editor.notice {
            ui.colored_label(ui.visuals().warn_fg_color, message);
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
            if ui.button("Save draft").clicked()
                && let Err(e) = self.state.save_draft()
                && self.state.editor.notice.is_none()
            {
                *notice = Some(e.to_string());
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

    fn reader(&mut self, ui: &mut Ui) {
        if let Some(file) = &self.state.view.selected_file {
            ui.heading(file.as_str());
            ui.separator();
        }
        ReviewBody::show(ui, &mut self.state);
    }
}
