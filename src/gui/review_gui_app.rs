use super::AttachedReviewSession;
use super::LiveWindowCapture;
use super::PendingReview;
use super::ReviewWindowState;
use super::SessionLauncherState;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use crate::store::SessionStore;
use crate::window_ipc::IncomingWindowRequest;
use crate::window_ipc::LiveWindowSnapshot;
use crate::window_ipc::WindowIpcServerHandle;
use crate::window_ipc::WindowRpcErrorKind as Kind;
use crate::window_ipc::WindowRpcRequest as Request;
use crate::window_ipc::WindowRpcResponse as Response;
use crate::window_ipc::WindowState;
use eframe::egui::CentralPanel;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Margin;
use eframe::egui::Panel;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;
use eframe::egui::{self};
use std::process;
use tokio::sync::mpsc;
use tokio::sync::oneshot;

#[derive(Debug)]
pub struct ReviewGuiApp {
    server: WindowIpcServerHandle,
    ipc_rx: mpsc::Receiver<IncomingWindowRequest>,
    ctx: Context,
    store: SessionStore,
    launcher: SessionLauncherState,
    active: Option<AttachedReviewSession>,
    previous: Option<(SessionId, ViewId)>,
    pending: Option<PendingReview>,
    notice: Option<String>,
}

impl eframe::App for ReviewGuiApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        LiveWindowCapture::handle_events(&self.ctx);
        self.finish_switch();
        if self.pending.is_none()
            && let Some(active) = &mut self.active
        {
            active.poll(&self.ctx, &mut self.notice);
        }
        self.dispatch();
        if self.pending.is_some() {
            Panel::top("loading").show(ui, |ui| {
                ui.label("Opening review…");
            });
            ui.disable();
        }
        if let Some(active) = &mut self.active {
            if active.show_reader(ui, &mut self.notice) {
                self.return_to_launcher();
            }
            return;
        }
        Panel::top("sessions").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Teamy Git · Sessions");
                if ui.button("Refresh").clicked() {
                    self.launcher.refresh(&self.store);
                }
                if let Some((id, view)) = self.previous.clone()
                    && ui.button("Back to review").clicked()
                {
                    self.switch(id, Some(view), None);
                }
            });
        });
        CentralPanel::default()
            .frame(Frame::central_panel(ui.style()).inner_margin(Margin::symmetric(20, 14)))
            .show(ui, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    if let Some(message) = &self.notice {
                        ui.colored_label(ui.visuals().warn_fg_color, message);
                        if ui.button("Dismiss").clicked() {
                            self.notice = None;
                        }
                    }
                    self.saved_sessions(ui);
                    ui.add_space(16.);
                    self.open_form(ui);
                });
            });
    }
}

impl ReviewGuiApp {
    pub(super) const DIRTY_HINT: &str = "Save or discard draft edits before switching sessions";

    fn dirty(&self) -> bool {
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
        Self {
            active: active.map(|state| AttachedReviewSession::attach(state, &ctx)),
            store,
            launcher,
            notice,
            server,
            ipc_rx,
            ctx,
            previous: None,
            pending: None,
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Viewport extents are rounded nonnegative physical pixels"
    )]
    fn snapshot(&self) -> LiveWindowSnapshot {
        let window_id = self.server.window_id();
        let active = self.active.as_ref().map(|a| &a.state);
        let scale = self.ctx.pixels_per_point();
        let size = self.ctx.viewport_rect().size() * scale;
        LiveWindowSnapshot {
            window_id: window_id.clone(),
            pid: process::id(),
            state: active.map_or(
                WindowState::Launcher {
                    saved_session_count: self.launcher.sessions.len(),
                },
                |r| WindowState::Review(r.identity()),
            ),
            provenance: StateProvenance::Live {
                window_id: window_id.to_string(),
            },
            explorer_visible: active.is_some_and(|r| r.view.explorer_visible),
            selected_file: active.and_then(|r| r.view.selected_file.clone()),
            open_tabs: active.map_or_else(Vec::new, |r| r.view.open_tabs.clone()),
            render_mode: active.map(|r| r.view.render_mode),
            dirty_draft_editor: self.dirty(),
            viewport_width_px: size.x.round() as u32,
            viewport_height_px: size.y.round() as u32,
            pixels_per_point: scale,
        }
    }

    fn dispatch(&mut self) {
        while let Ok(IncomingWindowRequest { request, reply }) = self.ipc_rx.try_recv() {
            let response = match request {
                Request::Show => Response::Snapshot(self.snapshot()),
                Request::Capture => {
                    LiveWindowCapture::request(&self.ctx, self.snapshot(), reply);
                    // Render this surface before applying further queued changes.
                    break;
                }
                _ if self.pending.is_some() => {
                    Response::error(Kind::InvalidInput, "A review is already opening")
                }
                Request::Attach { .. } | Request::Launcher if self.dirty() => {
                    Response::error(Kind::InvalidInput, Self::DIRTY_HINT)
                }
                Request::Attach {
                    session_id,
                    view_id,
                } => {
                    self.switch(session_id, view_id, Some(reply));
                    continue;
                }
                Request::Launcher => {
                    self.return_to_launcher();
                    Response::Snapshot(self.snapshot())
                }
                Request::Review(action) => match &mut self.active {
                    None => Response::error(Kind::NoReviewAttached, "no review attached"),
                    Some(active) => match active.state.apply_action(action) {
                        Ok(()) => Response::Snapshot(self.snapshot()),
                        Err(error) => ReviewWindowState::rpc_error(&error),
                    },
                },
            };
            let _ = reply.send(response);
        }
    }

    fn return_to_launcher(&mut self) {
        if let Some(active) = self.active.take() {
            self.previous = Some((active.state.session.session_id, active.state.view.view_id));
        }
        self.notice = None;
        self.launcher.refresh(&self.store);
        self.ctx.request_repaint();
    }

    fn switch(
        &mut self,
        id: SessionId,
        view: Option<ViewId>,
        reply: Option<oneshot::Sender<Response>>,
    ) {
        let store = self.store.clone();
        self.pending = Some(PendingReview::start(self.ctx.clone(), reply, move || {
            let view = match view {
                Some(view) => view,
                None => SessionLauncherState::resolve_default_view(&store, &id)?,
            };
            ReviewWindowState::load(store, id, view)
        }));
        self.ctx.request_repaint();
    }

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
            Ok(state) if !self.dirty() => {
                self.active = Some(AttachedReviewSession::attach(state, &self.ctx));
                self.notice = None;
                Response::Snapshot(self.snapshot())
            }
            Ok(_) => Response::error(Kind::InvalidInput, Self::DIRTY_HINT),
            Err(error) => {
                if pending.reply.is_none() {
                    self.notice = Some(error.to_string());
                }
                Response::error(Kind::InvalidInput, error.to_string())
            }
        };
        if let Some(reply) = pending.reply {
            let _ = reply.send(response);
        }
    }

    fn saved_sessions(&mut self, ui: &mut Ui) {
        ui.heading("Saved sessions");
        if let Some(error) = &self.launcher.load_error {
            ui.colored_label(ui.visuals().warn_fg_color, error);
        } else if self.launcher.sessions.is_empty() {
            ui.label("No saved review sessions yet. Open a pinned comparison below, or run teamy-git review open in a terminal.");
        }
        let mut chosen = None;
        for entry in &self.launcher.sessions {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!self.dirty(), egui::Button::new("Open"))
                    .on_disabled_hover_text(Self::DIRTY_HINT)
                    .clicked()
                {
                    chosen = Some(entry.session_id.clone());
                }
                ui.strong(entry.session_id.as_str());
                if let Some(pr) = entry.source.pr_number {
                    ui.label(format!("PR #{pr}"));
                }
                ui.monospace(format!(
                    "{}..{}",
                    entry.comparison.merge_base.short(),
                    entry.comparison.head.short()
                ));
                let count = entry.draft_count;
                ui.label(if count == 1 {
                    "1 draft".into()
                } else {
                    format!("{count} drafts")
                });
            });
            ui.weak(&entry.source.repo_path);
        }
        if let Some(id) = chosen {
            self.switch(id, None, None);
        }
    }

    fn open_form(&mut self, ui: &mut Ui) {
        ui.heading("Open pinned review");
        ui.add_space(8.);
        let form = &mut self.launcher;
        egui::Grid::new("pinned-review")
            .num_columns(2)
            .spacing([16., 8.])
            .show(ui, |ui| {
                for (label, value) in [
                    ("Repository path", &mut form.repo_path),
                    ("Base commit", &mut form.base),
                    ("Head commit", &mut form.head),
                    ("Merge base (optional)", &mut form.merge_base),
                    ("PR number (optional)", &mut form.pr_number),
                    ("Session ID (optional)", &mut form.session_id),
                ] {
                    ui.label(label);
                    ui.add(egui::TextEdit::singleline(value).desired_width(440.));
                    ui.end_row();
                }
            });
        ui.add_space(10.);
        if ui
            .add_enabled(!self.dirty(), egui::Button::new("Open review"))
            .on_disabled_hover_text(Self::DIRTY_HINT)
            .clicked()
            && let Ok((id, view)) = self.launcher.submit_open_review(&self.store)
        {
            self.switch(id, Some(view), None);
        }
        if let Some(error) = &self.launcher.form_error {
            ui.colored_label(ui.visuals().warn_fg_color, error);
        }
    }
}
