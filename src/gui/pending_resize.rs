use crate::window_ipc::LiveWindowSnapshot;
use crate::window_ipc::WindowRpcErrorKind as Kind;
use crate::window_ipc::WindowRpcResponse as Response;
use eframe::egui::Context;
use eframe::egui::Vec2;
use eframe::egui::ViewportCommand;
use std::time::Duration;
use std::time::Instant;
use tokio::sync::oneshot;

/// Wait for a native resize event before replying so a subsequent capture
/// sees the requested layout. A window manager may decline the command.
#[derive(Debug)]
pub(super) struct PendingResize {
    size: Vec2,
    started: Instant,
    reply: oneshot::Sender<Response>,
}

impl PendingResize {
    pub(super) const MIN_SIZE: Vec2 = Vec2::new(760.0, 460.0);

    pub(super) fn begin(
        ctx: &Context,
        width: u16,
        height: u16,
        reply: oneshot::Sender<Response>,
    ) -> Option<Self> {
        let size = Vec2::new(f32::from(width), f32::from(height));
        let physical = size * ctx.pixels_per_point();
        let limit = ctx.input(|input| u16::try_from(input.max_texture_side).unwrap_or(u16::MAX));
        if size.x < Self::MIN_SIZE.x || size.y < Self::MIN_SIZE.y {
            let _ = reply.send(Response::error(
                Kind::InvalidInput,
                format!(
                    "minimum window size is {} × {} points",
                    Self::MIN_SIZE.x,
                    Self::MIN_SIZE.y
                ),
            ));
            return None;
        }
        if physical.max_elem() > f32::from(limit) || physical.x * physical.y > 32_000_000.0 {
            let _ = reply.send(Response::error(
                Kind::InvalidInput,
                format!("viewport exceeds {limit} pixels on one side or 32 megapixels total"),
            ));
            return None;
        }
        if ctx.input(|input| input.viewport().maximized == Some(true)) {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
        }
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        ctx.request_repaint();
        Some(Self {
            size,
            started: Instant::now(),
            reply,
        })
    }

    pub(super) fn poll(
        self,
        ctx: &Context,
        snapshot: impl FnOnce() -> LiveWindowSnapshot,
    ) -> Option<Self> {
        let actual = ctx.viewport_rect().size();
        let difference = (actual - self.size).abs() * ctx.pixels_per_point();
        // Window managers round fractional physical sizes to pixels.
        let response = if difference.max_elem() <= 1.0 {
            Response::Snapshot(snapshot())
        } else if self.started.elapsed() >= Duration::from_secs(2) {
            Response::error(
                Kind::InvalidInput,
                format!(
                    "requested {} × {} points, window remained at {:.1} × {:.1} points",
                    self.size.x, self.size.y, actual.x, actual.y
                ),
            )
        } else {
            ctx.request_repaint_after(Duration::from_millis(20));
            return Some(self);
        };
        let _ = self.reply.send(response);
        None
    }
}
