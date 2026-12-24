use super::ReviewWindowState;
use super::theme;
use crate::operations::OperationError;
use crate::window_ipc::CloseAction;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Label;
use eframe::egui::ViewportCommand;
use std::time::Duration;
use tokio::sync::oneshot;
use tokio::sync::oneshot::error::TryRecvError;

#[derive(Debug, Default)]
pub(super) enum CloseState {
    #[default]
    Open,
    Confirm,
    AwaitingReply(oneshot::Receiver<()>),
    Closing,
}

impl CloseState {
    pub(super) fn busy(&self) -> bool {
        matches!(self, Self::AwaitingReply(_) | Self::Closing)
    }

    pub(super) fn handle(
        &mut self,
        action: CloseAction,
        review: Option<&mut ReviewWindowState>,
        delivered: Option<oneshot::Receiver<()>>,
    ) -> Result<(), OperationError> {
        match action {
            CloseAction::Request => {
                if review.is_some_and(|r| r.editor.dirty) {
                    *self = Self::Confirm;
                    return Ok(());
                }
            }
            CloseAction::Cancel { edit }
            | CloseAction::Save { edit }
            | CloseAction::Discard { edit } => {
                let state = review
                    .filter(|_| matches!(self, Self::Confirm))
                    .ok_or_else(|| OperationError::InvalidInput {
                        detail: "No close confirmation is pending.".into(),
                    })?;
                state.check_edit(edit)?;
                match action {
                    CloseAction::Save { .. } => state.save_draft()?,
                    CloseAction::Discard { .. } => state.discard(),
                    CloseAction::Cancel { .. } => {
                        *self = Self::Open;
                        state.editor.focus = true;
                        return Ok(());
                    }
                    CloseAction::Request => unreachable!(),
                }
            }
        }
        *self = delivered.map_or(Self::Closing, Self::AwaitingReply);
        Ok(())
    }

    pub(super) fn show(
        &mut self,
        ctx: &Context,
        review: Option<&mut ReviewWindowState>,
        notice: &mut Option<String>,
    ) {
        // Check after the editor has consumed this frame's input, including a
        // final keystroke delivered with a native title-bar close request.
        if ctx.input(|i| i.viewport().close_requested())
            && review.as_ref().is_some_and(|state| state.editor.dirty)
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            *self = Self::Confirm;
        }
        if matches!(self, Self::Confirm)
            && let Some(state) = review
            && let Some(action) = Self::dialog(ctx, state)
            && let Err(e) = self.handle(action, Some(state), None)
        {
            *notice = Some(e.to_string());
        }
        if let Self::AwaitingReply(ack) = self {
            match ack.try_recv() {
                Ok(()) => *self = Self::Closing,
                Err(TryRecvError::Closed) => {
                    *notice = Some("Could not confirm the close request with the terminal.".into());
                    *self = Self::Open;
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(16)),
            }
        }
        if matches!(self, Self::Closing) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn dialog(ctx: &Context, state: &ReviewWindowState) -> Option<CloseAction> {
        let edit = state.editor.revision?;
        let palette = theme::palette_from_ctx(ctx);
        let mut action = None;
        let modal = theme::modal("unsaved-draft")
            .frame(
                Frame::window(&ctx.global_style())
                    .inner_margin(22.)
                    .fill(palette.surface_color()),
            )
            .show(ctx, |ui| {
                ui.set_width(450.);
                ui.label(theme::title("Save your draft before closing?", 21.));
                ui.add_space(6.);
                if let Some(anchor) = &state.editor.pending_anchor {
                    ui.add(Label::new(theme::secondary(anchor.path.as_str())).truncate());
                }
                if let Some(message) = &state.editor.notice {
                    ui.colored_label(palette.warning_color(), message);
                } else {
                    ui.label("Your edits are only in this window. Saving keeps the comment on this device.");
                }
                ui.add_space(12.);
                ui.horizontal_wrapped(|ui| {
                    if theme::primary(ui, "Save and close", !state.editor.is_conflict).clicked() {
                        action = Some(CloseAction::Save { edit });
                    }
                    if theme::action(ui, "Discard and close").clicked() {
                        action = Some(CloseAction::Discard { edit });
                    }
                    if theme::action(ui, "Keep editing").clicked() {
                        action = Some(CloseAction::Cancel { edit });
                    }
                });
            });
        if modal.should_close() {
            return Some(CloseAction::Cancel { edit });
        }
        action
    }
}
