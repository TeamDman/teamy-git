use super::LiveWindowCapture;
use super::ReviewGuiApp;
use crate::window_ipc::WindowDisplay;
use eframe::App as _;
use eframe::egui::Context;
use eframe::egui::Event;
use eframe::egui::Pos2;
use eframe::egui::RawInput;
use eframe::egui::Rect;
use eframe::egui::Vec2;
use eframe::egui::ViewportCommand;
use eframe::egui::ViewportId;
use eframe::egui::emath::TSTransform;
use eframe::egui::epaint::Primitive;
use std::mem;
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use std::time::Instant;
use teamy_git_raster::SoftwarePainter;

/// Single virtual viewport. Never initializes winit, a GPU or a clipboard.
pub(super) struct HeadlessWindow {
    size: Vec2,
    scale: f32,
    start: Instant,
    events: Vec<Event>,
    painter: SoftwarePainter,
}

impl HeadlessWindow {
    pub(super) fn run(
        ctx: &Context,
        mut app: ReviewGuiApp,
        size: Vec2,
        scale: f32,
    ) -> eyre::Result<()> {
        let mut window = Self {
            size,
            scale,
            start: Instant::now(),
            events: Vec::new(),
            painter: SoftwarePainter::with_clear_color(
                app.clear_color(&ctx.global_style().visuals),
            ),
        };
        app.display = WindowDisplay::Headless;
        // A focused search field should not change PNG hashes or schedule a
        // repaint every half second while a script is idle.
        ctx.global_style_mut(|style| style.visuals.text_cursor.blink = false);
        // During a frame egui returns its own next deadline. Repaint requests
        // from the IPC server and workers must also wake an idle window. Keep
        // one token even when a request races the end of the current frame.
        let owner = thread::current().id();
        let (wake, asleep) = mpsc::sync_channel(1);
        ctx.set_request_repaint_callback(move |_| {
            if thread::current().id() != owner {
                let _ = wake.try_send(());
            }
        });
        loop {
            let start = Instant::now();
            let Some(delay) = window.frame(ctx, &mut app)? else {
                return Ok(());
            };
            if !window.events.is_empty() {
                continue;
            }
            // Bound spinner animations while work is pending. An IPC wake
            // bypasses the animation delay so status calls stay responsive.
            let wait = delay
                .clamp(Duration::from_millis(16), Duration::from_secs(3600))
                .saturating_sub(start.elapsed());
            let _ = asleep.recv_timeout(wait);
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The virtual viewport starts at a fixed size and only accepts validated u16 dimensions"
    )]
    fn frame(&mut self, ctx: &Context, app: &mut ReviewGuiApp) -> eyre::Result<Option<Duration>> {
        let rect = Rect::from_min_size(Pos2::ZERO, self.size);
        let mut input = RawInput {
            screen_rect: Some(rect),
            time: Some(self.start.elapsed().as_secs_f64()),
            max_texture_side: Some(8192),
            events: mem::take(&mut self.events),
            ..RawInput::default()
        };
        let viewport = input.viewports.entry(ViewportId::ROOT).or_default();
        viewport.native_pixels_per_point = Some(self.scale);
        viewport.inner_rect = Some(rect);
        viewport.outer_rect = Some(rect);
        viewport.focused = Some(true);
        let mut output = ctx.run_ui(input, |ui| app.draw(ui));
        let free = mem::take(&mut output.textures_delta.free);
        let changes = mem::take(&mut output.textures_delta.set);
        let root = output
            .viewport_output
            .remove(&ViewportId::ROOT)
            .ok_or_else(|| eyre::eyre!("Missing root viewport"))?;
        self.painter.update(
            changes
                .into_iter()
                .flat_map(|(id, patches)| patches.into_iter().map(move |patch| (id, patch))),
        )?;
        let mut next_size = self.size;
        for command in root.commands {
            match command {
                ViewportCommand::Close => return Ok(None),
                ViewportCommand::InnerSize(size) => next_size = size,
                ViewportCommand::Screenshot(user_data) => {
                    let scale = output.pixels_per_point;
                    let size =
                        [self.size.x, self.size.y].map(|points| (points * scale).round() as u16);
                    let mut meshes = ctx.tessellate(mem::take(&mut output.shapes), scale);
                    let transform = TSTransform::from_scaling(scale);
                    for job in &mut meshes {
                        job.clip_rect = transform * job.clip_rect;
                        if let Primitive::Mesh(mesh) = &mut job.primitive {
                            mesh.transform(transform);
                        }
                    }
                    let paint =
                        tracing::info_span!("paint_offscreen", width = size[0], height = size[1])
                            .in_scope(|| self.painter.paint(size, &meshes));
                    match paint {
                        Ok(image) => self.events.push(Event::Screenshot {
                            viewport_id: ViewportId::ROOT,
                            user_data,
                            image: Arc::new(image),
                        }),
                        Err(error) => LiveWindowCapture::failed(&user_data, &error),
                    }
                }
                _ => {}
            }
        }
        self.painter.free(&free);
        self.size = next_size;
        Ok(Some(root.repaint_delay))
    }
}
