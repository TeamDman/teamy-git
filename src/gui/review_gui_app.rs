use super::AttachedReviewSession;
use super::CheckPicker;
use super::CloseState;
use super::CommandPalette;
use super::DefinitionPicker;
use super::FindBar;
use super::LauncherAction;
use super::LauncherScreen;
use super::LiveWindowCapture;
use super::PaletteAction;
use super::PendingResize;
use super::PendingScreen;
use super::PickerAction;
use super::ReviewPicker;
use super::ReviewWindowState;
use super::Screen;
use super::SearchPicker;
use super::SessionLauncherState;
use crate::domain::LauncherMode;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use crate::operations::OperationError;
use crate::store::SessionStore;
use crate::window_ipc::DefinitionAction;
use crate::window_ipc::IncomingWindowRequest;
use crate::window_ipc::LauncherOptions;
use crate::window_ipc::LiveEditorSnapshot;
use crate::window_ipc::LiveWindowSnapshot;
use crate::window_ipc::WindowIpcServerHandle;
use crate::window_ipc::WindowRpcErrorKind as Kind;
use crate::window_ipc::WindowRpcRequest as Request;
use crate::window_ipc::WindowRpcResponse as Response;
use crate::window_ipc::WindowState;
use eframe::egui::Context;
use eframe::egui::Key;
use eframe::egui::Modifiers;
use eframe::egui::Panel;
use eframe::egui::Ui;
use std::process;
use tokio::sync::mpsc;
use tokio::sync::oneshot;

#[derive(Debug)]
pub struct ReviewGuiApp {
    server: WindowIpcServerHandle,
    ipc_rx: mpsc::Receiver<IncomingWindowRequest>,
    ctx: Context,
    store: SessionStore,
    launcher: LauncherScreen,
    active: Option<AttachedReviewSession>,
    previous: Option<(SessionId, ViewId)>,
    pending: Option<PendingScreen>,
    resize: Option<PendingResize>,
    close: CloseState,
    commands: Option<CommandPalette>,
    notice: Option<String>,
}

impl eframe::App for ReviewGuiApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        LiveWindowCapture::handle_events(&self.ctx);
        self.finish_switch();
        if self.can_show_commands() && CommandPalette::shortcut(&self.ctx) {
            self.commands = self
                .commands
                .is_none()
                .then(|| CommandPalette::new(String::new()));
        }
        if self.pending.is_none()
            && matches!(self.close, CloseState::Open)
            && let Some(active) = &mut self.active
        {
            active.poll(&self.ctx, &mut self.notice, self.commands.is_none());
        }
        if let Some(resize) = self.resize.take() {
            self.resize = resize.poll(&self.ctx, || self.snapshot());
        }
        self.dispatch();
        if !matches!(self.close, CloseState::Open)
            || self.commands.is_some()
            || self.active.as_ref().is_some_and(|a| a.picker.is_some())
        {
            ui.disable();
        }
        if let Some(pending) = &self.pending {
            Panel::top("loading").show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(pending.label);
                });
            });
            ui.disable();
        }
        if let Some(active) = &mut self.active {
            let mut commands = false;
            let to_launcher = active.show_reader(ui, &mut self.notice, &mut commands)
                || (ui.is_enabled()
                    && ui.input_mut(|input| {
                        !input.modifiers.shift && input.consume_key(Modifiers::COMMAND, Key::O)
                    }));
            if commands && ui.is_enabled() {
                self.commands = Some(CommandPalette::new(String::new()));
            } else if to_launcher && self.pending.is_none() && ui.is_enabled() {
                if self.dirty() {
                    self.notice = Some(Self::DIRTY_HINT.into());
                } else {
                    self.return_to_launcher(LauncherOptions::default(), None);
                }
            }
        } else if let Some(action) =
            self.launcher
                .show(ui, &mut self.notice, self.previous.is_some())
            && self.pending.is_none()
            && ui.is_enabled()
        {
            self.launcher_action(action);
        }
        if self.commands.is_some() {
            self.show_commands();
        } else {
            self.show_picker();
        }
        self.close.show(
            &self.ctx,
            self.active.as_mut().map(|a| &mut a.state),
            &mut self.notice,
        );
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
            launcher: LauncherScreen {
                form: launcher,
                ..LauncherScreen::default()
            },
            notice,
            server,
            ipc_rx,
            ctx,
            previous: None,
            pending: None,
            resize: None,
            close: CloseState::default(),
            commands: None,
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
            command_palette: self
                .commands
                .as_ref()
                .map(|palette| palette.snapshot(&self.launcher.form, active)),
            window_id: window_id.clone(),
            pid: process::id(),
            state: active.map_or(
                WindowState::Launcher {
                    saved_session_count: self.launcher.form.sessions.len(),
                },
                |r| WindowState::Review(r.identity()),
            ),
            provenance: StateProvenance::Live {
                window_id: window_id.to_string(),
            },
            launcher_mode: active.is_none().then_some(self.launcher.form.mode),
            workspace_root_count: self.launcher.form.workspace.roots.len(),
            pending_operation: if self.close.busy() {
                Some("Closing window…".into())
            } else {
                self.pending.as_ref().map(|task| task.label.to_owned())
            },
            matching_pull_requests: if active.is_none() {
                self.launcher.matching_pull_requests()
            } else {
                None
            },
            matching_repositories: if active.is_none() {
                self.launcher.matching_repositories()
            } else {
                None
            },
            launcher_picker: self
                .launcher
                .picker
                .as_ref()
                .filter(|_| active.is_none())
                .map(|(target, _)| *target),
            explorer_visible: active.is_some_and(|r| r.view.explorer_visible),
            drafts_visible: active.is_some_and(|r| r.view.drafts_visible),
            file_filter: active.map(|r| r.file_filter.clone()),
            progress: active.map(ReviewWindowState::review_progress),
            matching_files: active.map_or(0, |r| r.matching_files.len()),
            definition_picker: self
                .active
                .as_ref()
                .and_then(|a| a.picker.as_ref())
                .and_then(ReviewPicker::definitions)
                .map(DefinitionPicker::snapshot),
            search_picker: self
                .active
                .as_ref()
                .and_then(|a| a.picker.as_ref())
                .and_then(ReviewPicker::search)
                .map(SearchPicker::snapshot),
            check_picker: self
                .active
                .as_ref()
                .and_then(|a| a.picker.as_ref())
                .and_then(ReviewPicker::checks)
                .map(CheckPicker::snapshot),
            source_position: active.and_then(ReviewWindowState::source_position),
            find: active
                .and_then(|r| r.find_bar.as_ref())
                .map(FindBar::snapshot),
            selected_file: active.and_then(|r| r.view.selected_file.clone()),
            back_count: active.map_or(0, |state| state.history.back.len()),
            forward_count: active.map_or(0, |state| state.history.forward.len()),
            open_tabs: active.map_or_else(Vec::new, |r| r.view.open_tabs.clone()),
            render_mode: active.map(|r| {
                r.document
                    .as_ref()
                    .map_or(r.view.render_mode, |d| d.render_mode)
            }),
            dirty_draft_editor: self.dirty(),
            editor: active.and_then(|r| {
                let anchor = r.editor.pending_anchor.as_ref()?;
                Some(LiveEditorSnapshot {
                    revision: r.editor.revision?,
                    draft_id: r.editor.draft_id.clone(),
                    path: anchor.path.clone(),
                    blob_id: anchor.blob_id.clone(),
                    byte_range: anchor.byte_range,
                    conflict: r.editor.is_conflict,
                    confirming_close: matches!(self.close, CloseState::Confirm),
                })
            }),
            viewport_width_px: size.x.round() as u32,
            viewport_height_px: size.y.round() as u32,
            pixels_per_point: scale,
        }
    }

    fn dispatch(&mut self) {
        while let Ok(IncomingWindowRequest {
            request,
            reply,
            delivered,
        }) = self.ipc_rx.try_recv()
        {
            if !request.keeps_palette_open() {
                self.commands = None;
            }
            let response = match request {
                Request::Show => Response::Snapshot(self.snapshot()),
                _ if self.close.busy() => Response::error(Kind::InvalidInput, "Window is closing"),
                _ if self.resize.is_some() => {
                    Response::error(Kind::InvalidInput, "Window is resizing")
                }
                Request::Capture => {
                    LiveWindowCapture::request(&self.ctx, self.snapshot(), reply);
                    // Render this surface before applying further queued changes.
                    break;
                }
                _ if self.pending.is_some() => Response::error(
                    Kind::InvalidInput,
                    "A window operation is already in progress",
                ),
                Request::Close(action) => match self.close.handle(
                    action,
                    self.active.as_mut().map(|a| &mut a.state),
                    delivered,
                ) {
                    Ok(()) => Response::Snapshot(self.snapshot()),
                    Err(error) => ReviewWindowState::rpc_error(&error),
                },
                _ if matches!(self.close, CloseState::Confirm) => Response::error(
                    Kind::InvalidInput,
                    "Respond to the unsaved draft prompt before continuing",
                ),
                Request::Commands { query } => self.configure_commands(query),
                Request::Reload => {
                    let Some(active) = &mut self.active else {
                        self.return_to_launcher(LauncherOptions::default(), Some(reply));
                        continue;
                    };
                    match active.state.reload_from_store() {
                        Ok(()) => Response::Snapshot(self.snapshot()),
                        Err(error) => Response::error(Kind::Internal, error.to_string()),
                    }
                }
                Request::Submit if self.active.is_some() => Response::error(
                    Kind::InvalidInput,
                    "Return to the launcher before submitting a review",
                ),
                Request::Submit if self.launcher.picker.is_some() => Response::error(
                    Kind::InvalidInput,
                    "Finish choosing a source before submitting the launcher form",
                ),
                Request::Submit => {
                    self.submit(Some(reply));
                    continue;
                }
                Request::Resize { width, height } => {
                    self.resize = PendingResize::begin(&self.ctx, width, height, reply);
                    continue;
                }
                Request::Attach { .. } | Request::Launcher(_) if self.dirty() => {
                    Response::error(Kind::InvalidInput, Self::DIRTY_HINT)
                }
                Request::Attach {
                    session_id,
                    view_id,
                } => {
                    self.switch(session_id, view_id, Some(reply));
                    continue;
                }
                Request::Launcher(options) => {
                    self.return_to_launcher(options, Some(reply));
                    continue;
                }
                Request::Definition(action) => {
                    self.picker_action(PickerAction::Definition(action), Some(reply));
                    continue;
                }
                Request::Search(action) => {
                    self.picker_action(PickerAction::Search(action), Some(reply));
                    continue;
                }
                Request::Checks(action) => {
                    self.picker_action(PickerAction::Checks(action), Some(reply));
                    continue;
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

    fn can_show_commands(&self) -> bool {
        self.pending.is_none()
            && matches!(self.close, CloseState::Open)
            && self
                .active
                .as_ref()
                .map_or_else(|| self.launcher.picker.is_none(), |a| a.picker.is_none())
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
            PaletteAction::Mode(mode) => self.launcher.form.mode = mode,
            PaletteAction::Pick(picker) => self.launcher_action(LauncherAction::Pick(picker)),
            PaletteAction::Refresh => self.launcher_action(LauncherAction::Refresh),
            PaletteAction::Submit => self.launcher_action(LauncherAction::Open),
            PaletteAction::Reviews => self.return_to_launcher(LauncherOptions::default(), None),
            PaletteAction::Reader(action) => {
                if let Some(active) = &mut self.active {
                    active.action(action, &mut self.notice);
                }
            }
            PaletteAction::Comment => {
                if let Some(active) = &mut self.active {
                    active.start_comment(&mut self.notice);
                }
            }
            PaletteAction::Save => {
                if let Some(active) = &mut self.active
                    && let Err(error) = active.state.save_draft()
                {
                    self.notice = Some(error.to_string());
                }
            }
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
                    .map(|symbol| {
                        PickerAction::Definition(DefinitionAction::Search {
                            symbol,
                            jump_if_unique: Some(revision),
                        })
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
                Ok(None) => Response::Snapshot(self.snapshot()),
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
        if let Some(picker) = self.active.as_mut().and_then(|a| a.picker.as_mut()) {
            picker.set_error(message);
        } else {
            self.notice = Some(message);
        }
    }

    fn return_to_launcher(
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
            LauncherAction::Commands => self.commands = Some(CommandPalette::new(String::new())),
            LauncherAction::Resume(id) => self.switch(id, None, None),
            LauncherAction::Refresh => self.return_to_launcher(LauncherOptions::default(), None),
            LauncherAction::Back => {
                if let Some((id, view)) = self.previous.clone() {
                    self.switch(id, Some(view), None);
                }
            }
            LauncherAction::Open => self.submit(None),
            navigation => {
                let launcher = self.launcher.clone();
                let store = self.store.clone();
                self.pending = Some(PendingScreen::start(
                    self.ctx.clone(),
                    "Loading choices…",
                    None,
                    move || launcher.navigate(&store, navigation),
                ));
            }
        }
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
            Ok(()) => Response::Snapshot(self.snapshot()),
            Err(error) => {
                if show_error {
                    self.show_picker_error(error.to_string());
                }
                ReviewWindowState::rpc_error(&error)
            }
        }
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
            Ok(Screen::Definitions(report, revision)) => self
                .finish_picker(pending.reply.is_none(), |active| {
                    active.finish_definitions(*report, revision)
                }),
            Ok(Screen::Search(picker)) => self.finish_picker(pending.reply.is_none(), |active| {
                active.finish_search(picker)
            }),
            Ok(Screen::Checks(picker)) => self.finish_picker(pending.reply.is_none(), |active| {
                active.finish_checks(*picker)
            }),
            Ok(_) if self.dirty() => Response::error(Kind::InvalidInput, Self::DIRTY_HINT),
            Ok(Screen::Review(review)) => {
                self.active = Some(AttachedReviewSession::attach(*review, &self.ctx));
                self.launcher.picker = None;
                self.launcher.form.session_id.clear();
                self.notice = None;
                Response::Snapshot(self.snapshot())
            }
            Ok(Screen::Launcher(launcher)) => {
                if let Some(active) = self.active.take() {
                    self.previous =
                        Some((active.state.session.session_id, active.state.view.view_id));
                }
                self.launcher = *launcher;
                self.notice = None;
                Response::Snapshot(self.snapshot())
            }
            Err(error) => {
                if pending.reply.is_none() {
                    self.show_picker_error(error.to_string());
                }
                Response::error(Kind::InvalidInput, error.to_string())
            }
        };
        if let Some(reply) = pending.reply {
            let _ = reply.send(response);
        }
    }
}
