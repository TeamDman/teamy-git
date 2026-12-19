use super::KeybindingTable;
use super::LiveWindowCapture;
use super::ReviewGuiApp;
use super::ReviewWindowState;
use super::StoreChangeWatcher;
use super::UiAction;
use crate::document::DocumentBlock;
use crate::document::DocumentBlockKind;
use crate::document::DocumentContentState;
use crate::document::TextStyle;
use crate::domain::AnchorResolutionError;
use crate::domain::BaseDeletionIndicator;
use crate::domain::BlobId;
use crate::domain::DraftStaleness;
use crate::domain::FileChangeKind;
use crate::domain::NonAnchorableReason;
use crate::domain::RenderMode;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::DraftSummary;
use crate::operations::ViewShowOperation;
use crate::operations::ViewShowRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use crate::window_ipc::IncomingWindowRequest;
use crate::window_ipc::WindowIpcServer;
use crate::window_ipc::WindowIpcServerHandle;
use eframe::egui::CentralPanel;
use eframe::egui::Color32;
use eframe::egui::Context;
use eframe::egui::FontId;
use eframe::egui::Frame;
use eframe::egui::Margin;
use eframe::egui::Panel;
use eframe::egui::ScrollArea;
use eframe::egui::Stroke;
use eframe::egui::TextEdit;
use eframe::egui::TextFormat;
use eframe::egui::Ui;
use eframe::egui::text::LayoutJob;
use eframe::egui::text_edit::TextEditOutput;
use eframe::egui::{self};
use std::sync::Arc;
use std::sync::OnceLock;
use tokio::runtime::Handle;
use tokio::sync::mpsc;

#[derive(Debug)]
pub struct AttachedReviewSession {
    pub(super) state: ReviewWindowState,
    pub(super) ipc_rx: mpsc::Receiver<IncomingWindowRequest>,
    pub(super) watcher_rx: mpsc::Receiver<()>,
    pub(super) _server: WindowIpcServerHandle,
    pub(super) _watcher: StoreChangeWatcher,
}
impl AttachedReviewSession {
    /// # Errors
    /// Returns validation, watcher setup, IPC or review loading failures.
    pub fn open(
        runtime: &Handle,
        app_home: AppHome,
        store: SessionStore,
        session_id: SessionId,
        view_id: ViewId,
        context: Arc<OnceLock<Context>>,
    ) -> eyre::Result<Self> {
        let _guard = runtime.enter();
        ViewShowOperation::execute(
            &store,
            ViewShowRequest {
                session_id: session_id.clone(),
                view_id: view_id.clone(),
            },
        )?;
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            if let Some(ctx) = context.get() {
                ctx.request_repaint();
            }
        });
        let (ipc_tx, ipc_rx) = mpsc::channel(32);
        let (tx, watcher_rx) = mpsc::channel(1);
        let watcher = StoreChangeWatcher::start(
            store.session_file_path(&session_id),
            store.view_file_path(&session_id, &view_id),
            tx,
            Arc::clone(&wake),
        );
        let server =
            WindowIpcServer::start(app_home, session_id.clone(), view_id.clone(), ipc_tx, wake)?;
        let state =
            ReviewWindowState::load(store, server.window_id().clone(), session_id, view_id)?;

        Ok(Self {
            state,
            ipc_rx,
            watcher_rx,
            _server: server,
            _watcher: watcher,
        })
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
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Physical viewport dimensions are nonnegative rounded pixel counts"
    )]
    pub(super) fn poll(&mut self, ctx: &Context, shortcuts: bool, notice: &mut Option<String>) {
        let scale = ctx.pixels_per_point();
        let size = ctx.viewport_rect().size() * scale;
        self.state.viewport_width_px = size.x.round() as u32;
        self.state.viewport_height_px = size.y.round() as u32;
        self.state.pixels_per_point = scale;
        LiveWindowCapture::handle_events(ctx);
        let mut reloaded = false;
        while self.watcher_rx.try_recv().is_ok() {
            reloaded = true;
        }
        if reloaded {
            self.action(UiAction::ReloadFromStore, notice);
        }
        if shortcuts {
            self.shortcuts(ctx, notice);
        }
        while let Ok(message) = self.ipc_rx.try_recv() {
            if let Some(response) = self.state.handle_ipc_request(message.request) {
                let _ = message.reply.send(response);
            } else {
                LiveWindowCapture::request(ctx, self.state.snapshot(), message.reply);
                break;
            }
        }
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
        let state = &mut self.state;
        let Some(doc) = &state.document else {
            ui.label("No changed file selected.");
            return;
        };
        ui.heading(doc.path.as_str());
        ui.separator();
        let (blocks, trailing) = match &doc.state {
            DocumentContentState::NonAnchorable { reason, byte_len } => {
                let message = match reason {
                    NonAnchorableReason::InvalidUtf8 => "Invalid UTF-8",
                    NonAnchorableReason::BinaryContent => "Binary content",
                    NonAnchorableReason::DeletedOnHead => "Deleted on head",
                    NonAnchorableReason::UnsupportedFileType => "Unsupported file type",
                };
                let blob = doc.blob_id.as_ref().map_or("no head blob", BlobId::as_str);
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!("{message} · Comments unavailable\nBlob {blob} · {byte_len} bytes"),
                );
                return;
            }
            DocumentContentState::Anchorable {
                blocks,
                trailing_deletions,
                ..
            } => (blocks, trailing_deletions),
        };
        let drafts: Vec<_> = state
            .session
            .drafts
            .iter()
            .filter(|d| d.path == doc.path && d.staleness == DraftStaleness::Fresh)
            .collect();
        let source = doc.render_mode == RenderMode::PlainSource;
        ScrollArea::vertical()
            .id_salt(("reader", &doc.path, source))
            .show(ui, |ui| {
                for (index, block) in blocks.iter().enumerate() {
                    Self::deletions(ui, &block.deletions_before);
                    let output = ui
                        .push_id((&doc.path, source, index), |ui| {
                            Self::passage(ui, block, &drafts)
                        })
                        .inner;
                    if drafts.iter().any(|d| {
                        Some(&d.draft_id) == state.jump_to_draft_id.as_ref()
                            && block.overlaps_byte_range(&d.byte_range)
                    }) {
                        output.response.scroll_to_me(Some(egui::Align::Center));
                        state.jump_to_draft_id = None;
                    }
                    if output.response.has_focus()
                        && let Some(range) = output.cursor_range
                    {
                        let chars = range.as_sorted_char_range();
                        state.active_selection = None;
                        state.selection_error = None;
                        if !chars.is_empty() {
                            match doc.build_anchor(
                                state.session.source.clone(),
                                state.session.comparison.clone(),
                                index,
                                chars.start.0..chars.end.0,
                            ) {
                                Ok(anchor) => state.active_selection = Some(anchor),
                                Err(AnchorResolutionError::AmbiguousSourceMapping {
                                    reason,
                                    ..
                                }) => {
                                    state.selection_error =
                                        Some(format!("Ambiguous source mapping. {reason}"));
                                }
                                Err(e) => state.selection_error = Some(e.to_string()),
                            }
                        }
                    }
                    if !source {
                        ui.add_space(10.);
                    }
                }
                Self::deletions(ui, trailing);
            });
    }
    fn deletions(ui: &mut Ui, items: &[BaseDeletionIndicator]) {
        for item in items {
            let lines = item.base_lines;
            let count = item.deleted_line_count;
            let noun = if count == 1 { "line" } else { "lines" };
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!(
                    "− {count} deleted {noun} from base lines {}–{}",
                    lines.start_line, lines.end_line
                ),
            );
        }
    }
    fn passage(ui: &mut Ui, block: &DocumentBlock, drafts: &[&DraftSummary]) -> TextEditOutput {
        let marker = match block.kind {
            DocumentBlockKind::ListItem => "•".to_owned(),
            DocumentBlockKind::PlainLine { line_number } => format!("{line_number:>4}"),
            _ => return Self::block(ui, block, drafts),
        };
        // Keep the margin outside the selectable character range.
        ui.horizontal_top(|ui| {
            ui.label(egui::RichText::new(marker).monospace().weak());
            Self::block(ui, block, drafts)
        })
        .inner
    }
    fn block(ui: &mut Ui, block: &DocumentBlock, drafts: &[&DraftSummary]) -> TextEditOutput {
        let mut content = block.text.as_str();
        let mut layout = |ui: &Ui, _: &dyn egui::TextBuffer, width: f32| {
            let mut job = LayoutJob::default();
            job.wrap.max_width = width;
            let mut index = 0;
            for run in &block.runs {
                let mut format = Self::format(ui, block.kind, run.style);
                let mut start = 0;

                for (offset, _) in run.text.char_indices() {
                    let added = block.added_char_mask[index];
                    let marked = drafts
                        .iter()
                        .any(|d| block.char_is_in_byte_range(index, &d.byte_range));
                    let background = if added {
                        Color32::from_rgba_unmultiplied(46, 160, 67, 42)
                    } else {
                        Color32::TRANSPARENT
                    };
                    let underline = if marked {
                        Stroke::new(2., ui.visuals().hyperlink_color)
                    } else {
                        Stroke::NONE
                    };
                    if format.background != background || format.underline != underline {
                        if offset > start {
                            job.append(&run.text[start..offset], 0., format.clone());
                        }
                        start = offset;
                        format.background = background;
                        format.underline = underline;
                    }
                    index += 1;
                }
                job.append(&run.text[start..], 0., format);
            }
            ui.fonts_mut(|fonts| fonts.layout_job(job))
        };
        TextEdit::multiline(&mut content)
            .frame(egui::Frame::NONE)
            .desired_rows(1)
            .desired_width(f32::INFINITY)
            .layouter(&mut layout)
            .show(ui)
    }
    fn format(ui: &Ui, kind: DocumentBlockKind, style: TextStyle) -> TextFormat {
        let font_id = match kind {
            DocumentBlockKind::PlainLine { .. } | DocumentBlockKind::CodeBlock => {
                FontId::monospace(15.)
            }
            _ if style == TextStyle::Code => FontId::monospace(15.),
            DocumentBlockKind::Heading { level } => {
                FontId::proportional(30. - 2. * f32::from(level))
            }
            _ => FontId::proportional(17.),
        };
        let color = match style {
            TextStyle::Strong => {
                if ui.visuals().dark_mode {
                    Color32::from_rgb(245, 248, 252)
                } else {
                    ui.visuals().strong_text_color()
                }
            }
            TextStyle::Code | TextStyle::Link => ui.visuals().hyperlink_color,
            _ if ui.visuals().dark_mode => Color32::from_rgb(214, 220, 228),
            _ => ui.visuals().text_color(),
        };
        TextFormat {
            font_id,
            color,
            italics: style == TextStyle::Emphasis || kind == DocumentBlockKind::BlockQuote,
            strikethrough: if style == TextStyle::Strikethrough {
                Stroke::new(1., color)
            } else {
                Stroke::NONE
            },
            ..Default::default()
        }
    }
}
