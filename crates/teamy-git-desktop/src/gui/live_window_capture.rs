use self::LiveWindowCapture as PendingCapture;
use crate::window_ipc::LiveWindowCapturePayload;
use crate::window_ipc::LiveWindowSnapshot;
use crate::window_ipc::WindowRpcErrorKind;
use crate::window_ipc::WindowRpcResponse;
use eframe::egui::Color32;
use eframe::egui::ColorImage;
use eframe::egui::Context;
use eframe::egui::Event;
use eframe::egui::Order;
use eframe::egui::UserData;
use eframe::egui::ViewportCommand;
use eframe::egui::layers::PaintList;
use image::ColorType;
use image::ImageEncoder;
use image::codecs::png::PngEncoder;
use std::sync::Arc;
use std::sync::Mutex;
use tokio::sync::oneshot;
use tokio::task::spawn_blocking;

#[derive(Debug)]
pub struct LiveWindowCapture {
    snapshot: LiveWindowSnapshot,
    reply: Mutex<Option<oneshot::Sender<WindowRpcResponse>>>,
}
impl LiveWindowCapture {
    pub fn request(
        ctx: &Context,
        snapshot: LiveWindowSnapshot,
        reply: oneshot::Sender<WindowRpcResponse>,
    ) {
        ctx.send_viewport_cmd(ViewportCommand::Screenshot(UserData::new(PendingCapture {
            snapshot,
            reply: Mutex::new(Some(reply)),
        })));
        ctx.request_repaint();
    }
    /// Omit only tooltip paint lists, after UI interaction and layout.
    /// Leave the input stream, open popups and tooltip timing untouched.
    pub(super) fn omit_tooltips(ctx: &Context) {
        let tooltips: Vec<_> = ctx.memory(|memory| {
            memory
                .layer_ids()
                .filter(|layer| layer.order == Order::Tooltip)
                .collect()
        });
        ctx.graphics_mut(|layers| {
            for layer in tooltips {
                if let Some(paint) = layers.get_mut(layer) {
                    *paint = PaintList::default();
                }
            }
        });
    }

    pub(super) fn failed(user_data: &UserData, error: &eyre::Report) {
        if let Some(pending) = user_data
            .data
            .as_ref()
            .and_then(|data| data.downcast_ref::<PendingCapture>())
            && let Ok(mut slot) = pending.reply.lock()
            && let Some(reply) = slot.take()
        {
            let _ = reply.send(WindowRpcResponse::error(
                WindowRpcErrorKind::CaptureUnavailable,
                error.to_string(),
            ));
        }
    }

    pub fn handle_events(ctx: &Context) {
        let target = ctx.viewport_id();
        ctx.input(|input| {
            for event in &input.events {
                if let Event::Screenshot {
                    viewport_id,
                    user_data,
                    image,
                } = event
                    && *viewport_id == target
                    && let Some(pending) = user_data
                        .data
                        .as_ref()
                        .and_then(|data| data.downcast_ref::<PendingCapture>())
                    && let Ok(mut slot) = pending.reply.lock()
                    && let Some(reply) = slot.take()
                {
                    let snapshot = pending.snapshot.clone();
                    let image = Arc::clone(image);
                    spawn_blocking(move || {
                        let response = match Self::encode(snapshot, &image) {
                            Ok(payload) => WindowRpcResponse::Capture(payload),
                            Err(error) => WindowRpcResponse::Error {
                                kind: WindowRpcErrorKind::CaptureUnavailable,
                                message: error.to_string(),
                                expected_revision: None,
                                actual_revision: None,
                            },
                        };
                        let _ = reply.send(response);
                    });
                }
            }
        });
    }
    #[tracing::instrument(name = "encode_capture", level = "info", skip_all)]
    fn encode(
        mut snapshot: LiveWindowSnapshot,
        image: &ColorImage,
    ) -> eyre::Result<LiveWindowCapturePayload> {
        snapshot.viewport_width_px = image.size[0].try_into()?;
        snapshot.viewport_height_px = image.size[1].try_into()?;
        // Native opaque surfaces already have the PNG channel order. Only convert
        // if premultiplied alpha can actually change a channel.
        let convert = tracing::info_span!("prepare_capture_rgba").entered();
        let converted;
        let rgba = if image.pixels.iter().all(|p| p.a() == 255) {
            image.as_raw()
        } else {
            converted = image
                .pixels
                .iter()
                .map(Color32::to_srgba_unmultiplied)
                .collect::<Vec<_>>();
            converted.as_flattened()
        };
        drop(convert);
        let mut png_bytes = Vec::new();
        PngEncoder::new(&mut png_bytes).write_image(
            rgba,
            snapshot.viewport_width_px,
            snapshot.viewport_height_px,
            ColorType::Rgba8.into(),
        )?;
        Ok(LiveWindowCapturePayload {
            snapshot,
            png_bytes,
        })
    }
}

#[test]
fn capture_can_hide_only_the_tooltip_without_dismissing_it() {
    use eframe::egui::RawInput;
    use eframe::egui::Shape;
    use eframe::egui::Tooltip;

    let ctx = Context::default();
    let frame = |hide| {
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            let widget = ui.label("File browser");
            Tooltip::for_widget(&widget).show(|ui| {
                ui.label("Hover hint");
            });
            if hide {
                LiveWindowCapture::omit_tooltips(&ctx);
            }
        });
        output.textures_delta.clear();
        let drawn = |value: &str| {
            output.shapes.iter().any(
                |shape| matches!(&shape.shape, Shape::Text(text) if text.galley.text() == value),
            )
        };
        assert!(drawn("File browser"));
        drawn("Hover hint")
    };
    // Let the popup measure itself before inspecting its visible text.
    frame(false);
    assert!(frame(false));
    assert!(!frame(true));
    assert!(frame(false));
}
