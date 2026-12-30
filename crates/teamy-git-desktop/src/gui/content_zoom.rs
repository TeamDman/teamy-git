use super::ReviewGuiApp;
use super::UiAction;
use eframe::egui::Align2;
use eframe::egui::Area;
use eframe::egui::Context;
use eframe::egui::Event;
use eframe::egui::Frame;
use eframe::egui::Id;
use eframe::egui::LayerId;
use eframe::egui::MouseWheelUnit;
use eframe::egui::Order;
use eframe::egui::Pos2;
use eframe::egui::RawInput;
use eframe::egui::Rect;
use eframe::egui::Ui;
use eframe::egui::vec2;
use std::time::Duration;
use std::time::Instant;
use teamy_git_review::content_zoom::ContentZoom;
use teamy_git_review::content_zoom::DEFAULT_FONT_SIZE;
use teamy_git_review::content_zoom::ZoomChange;
use teamy_git_review::paths::AppHome;

const SAVE_DELAY: Duration = Duration::from_millis(160);
const POLL_DELAY: Duration = Duration::from_millis(600);
const TOAST_TIME: Duration = Duration::from_millis(1800);

#[derive(Clone, Copy, Debug)]
struct Scale {
    animated: f32,
    target: f32,
}

#[derive(Debug)]
pub(super) struct ReaderZoom {
    home: AppHome,
    saved: ContentZoom,
    target: ContentZoom,
    save_at: Option<Instant>,
    read_at: Instant,
    toast_until: Option<Instant>,
    fractional: f32,
    keyboard_zoom: bool,
}

type Viewports = Vec<(Rect, LayerId)>;

fn viewport_id() -> Id {
    Id::new("teamy-git-reader-viewports")
}
fn pending_id() -> Id {
    Id::new("teamy-git-zoom-requests")
}
fn scale_id() -> Id {
    Id::new("teamy-git-content-scale")
}

pub(super) fn clear_viewports(ctx: &Context) {
    ctx.data_mut(|data| data.remove::<Viewports>(viewport_id()));
}

/// Register the actual content region, excluding header, navigation and draft editors.
/// The next raw input hook uses the last painted hit rectangles, just like egui.
pub(super) fn register(ui: &Ui) {
    if !ui.is_enabled() {
        return;
    }
    let rect = ui.available_rect_before_wrap().intersect(ui.clip_rect());
    let layer = ui.layer_id();
    ui.data_mut(|data| {
        data.get_temp_mut_or_default::<Viewports>(viewport_id())
            .push((rect, layer));
    });
}

pub(super) fn request(ctx: &Context, action: UiAction) {
    let change = match action {
        UiAction::ZoomIn => ZoomChange::Step(1),
        UiAction::ZoomOut => ZoomChange::Step(-1),
        UiAction::ResetZoom => ZoomChange::Reset,
        _ => return,
    };
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<ZoomChange>>(pending_id())
            .push(change);
    });
    ctx.request_repaint();
}

pub(super) fn size(ui: &Ui, large_reflow: bool) -> f32 {
    ui.data(|d| d.get_temp::<Scale>(scale_id()))
        .map_or(f32::from(DEFAULT_FONT_SIZE), |scale| {
            if large_reflow {
                scale.target
            } else {
                scale.animated
            }
        })
}

fn consume_wheel(
    input: &mut RawInput,
    mut pointer: Option<Pos2>,
    over_content: impl Fn(Pos2) -> bool,
) -> f32 {
    if !input.focused {
        return 0.;
    }
    let mut steps = 0.;
    input.events.retain(|event| {
        match event {
            Event::PointerMoved(pos) => pointer = Some(*pos),
            Event::PointerGone => pointer = None,
            Event::MouseWheel {
                delta,
                unit,
                modifiers,
                ..
            } if modifiers.ctrl
                && !modifiers.alt
                && !modifiers.shift
                && !modifiers.mac_cmd
                && delta.y.is_finite()
                && delta.y != 0.
                && pointer.is_some_and(&over_content) =>
            {
                steps += match unit {
                    MouseWheelUnit::Point => delta.y / 48.,
                    MouseWheelUnit::Line => delta.y,
                    MouseWheelUnit::Page => delta.y.signum(),
                };
                return false;
            }
            _ => {}
        }
        true
    });
    steps
}

impl ReviewGuiApp {
    pub(super) fn route_zoom(&mut self, ctx: &Context, input: &mut RawInput) {
        let regions = ctx
            .data_mut(|d| d.remove_temp::<Viewports>(viewport_id()))
            .unwrap_or_default();
        if self.pending.is_some()
            || self.commands.is_some()
            || self.hotkeys.editing()
            || regions.is_empty()
        {
            return;
        }
        let steps = consume_wheel(input, ctx.pointer_latest_pos(), |pos| {
            regions
                .iter()
                .any(|(rect, layer)| rect.contains(pos) && ctx.layer_id_at(pos) == Some(*layer))
        });
        self.zoom.wheel(steps, Instant::now());
    }
}

impl ReaderZoom {
    pub fn new(home: &AppHome, ctx: &Context) -> Self {
        let saved = ContentZoom::load(home).unwrap_or_default();
        Self {
            home: home.clone(),
            saved,
            target: saved,
            save_at: None,
            read_at: Instant::now(),
            toast_until: None,
            fractional: 0.,
            keyboard_zoom: ctx.options(|o| o.zoom_with_keyboard),
        }
    }

    fn change(&mut self, change: ZoomChange, now: Instant) {
        self.target = self.target.changed(change);
        self.save_at = Some(now + SAVE_DELAY);
        self.toast_until = Some(now + TOAST_TIME);
    }

    fn wheel(&mut self, steps: f32, now: Instant) {
        self.fractional = (self.fractional + steps).clamp(-32., 32.);
        while self.fractional.abs() >= 1. {
            let direction = if self.fractional > 0. { 1 } else { -1 };
            self.change(ZoomChange::Step(direction), now);
            self.fractional -= f32::from(direction);
        }
    }

    pub fn flush(&mut self, notice: &mut Option<String>) {
        if self.save_at.take().is_none() {
            return;
        }
        if self.saved == self.target {
            return;
        }
        match ContentZoom::apply_if_current(
            &self.home,
            ZoomChange::Set(self.target.font_size),
            Some(self.saved),
        ) {
            Ok(prefs) => self.saved = prefs,
            Err(error) => {
                self.target = self.saved;
                self.read_at = Instant::now();
                *notice = Some(format!("Cannot save content size. {error}"));
            }
        }
    }

    pub fn begin(&mut self, ctx: &Context, notice: &mut Option<String>, in_review: bool) {
        // egui's end-of-frame global zoom must not react to an unbound reader key.
        let global = self.keyboard_zoom && !in_review && !ctx.text_edit_focused();
        ctx.options_mut(|options| options.zoom_with_keyboard = global);
        let now = Instant::now();
        let requests = ctx.data_mut(|d| d.remove_temp::<Vec<ZoomChange>>(pending_id()));
        for change in requests.into_iter().flatten() {
            self.change(change, now);
        }
        if let Some(deadline) = self.save_at {
            if now >= deadline || ctx.input(|i| i.viewport().close_requested()) {
                self.flush(notice);
            } else {
                ctx.request_repaint_after(deadline.saturating_duration_since(now));
            }
        } else if now >= self.read_at {
            self.read_at = now + POLL_DELAY;
            match ContentZoom::load(&self.home) {
                Ok(prefs) if prefs != self.saved => {
                    self.target = prefs;
                    self.saved = prefs;
                    self.toast_until = Some(now + TOAST_TIME);
                }
                Err(error) => *notice = Some(error.to_string()),
                Ok(_) => {}
            }
        }
        let target = f32::from(self.target.font_size);
        let duration = ctx.global_style().animation_time.min(0.14);
        let animated = if duration > 0. {
            ctx.animate_value_with_time(scale_id(), target, duration)
        } else {
            target
        };
        ctx.data_mut(|d| d.insert_temp(scale_id(), Scale { animated, target }));
    }

    pub fn toast(&mut self, ctx: &Context) {
        let Some(until) = self.toast_until else {
            return;
        };
        let now = Instant::now();
        if now >= until {
            self.toast_until = None;
            return;
        }
        let area = ctx
            .data(|d| d.get_temp::<Viewports>(viewport_id()))
            .and_then(|rects| {
                let hover = ctx.pointer_latest_pos();
                rects
                    .iter()
                    .rev()
                    .find(|(rect, _)| hover.is_some_and(|point| rect.contains(point)))
                    .or_else(|| rects.last())
                    .copied()
            });
        let Some((viewport, _)) = area else {
            return;
        };
        ctx.request_repaint_after(until.saturating_duration_since(now));
        Area::new(Id::new("teamy-git-zoom-toast"))
            .order(Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(viewport.center_bottom() - vec2(0., 18.))
            .movable(false)
            .show(ctx, |ui| {
                Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(format!("{} pt", self.target.font_size));
                        if ui
                            .button(format!("Reset to {DEFAULT_FONT_SIZE} pt"))
                            .clicked()
                        {
                            request(ctx, UiAction::ResetZoom);
                        }
                    });
                });
            });
    }
}

#[test]
fn only_control_wheel_over_content_is_removed_before_egui_scroll_and_zoom() {
    use eframe::egui::Modifiers;
    use eframe::egui::TouchPhase;
    use eframe::egui::pos2;
    let wheel = |modifiers| Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0., 1.),
        phase: TouchPhase::Move,
        modifiers,
    };
    let mut input = RawInput {
        focused: true,
        events: vec![
            Event::PointerMoved(pos2(10., 10.)),
            wheel(Modifiers::CTRL),
            Event::PointerMoved(pos2(210., 10.)),
            wheel(Modifiers::NONE),
            wheel(Modifiers::CTRL),
            wheel(Modifiers::CTRL | Modifiers::ALT),
        ],
        ..RawInput::default()
    };
    assert!((consume_wheel(&mut input, None, |pos| pos.x > 100.) - 1.).abs() < f32::EPSILON);
    assert_eq!(input.events.len(), 5);
    assert_eq!(input.events[1], wheel(Modifiers::CTRL));
    assert_eq!(input.events[3], wheel(Modifiers::NONE));
    input.focused = false;
    assert_eq!(
        consume_wheel(&mut input, Some(pos2(210., 10.)), |_| true).to_bits(),
        0_f32.to_bits()
    );
    assert_eq!(input.events.len(), 5);
}
