use super::AttachedReviewSession;
use super::markdown_panes;
use super::test_review::markdown_fixture;
use super::theme;
use crate::domain::RenderMode;
use eframe::egui::Context;
use eframe::egui::Event;
use eframe::egui::Id;
use eframe::egui::Modifiers;
use eframe::egui::PointerButton;
use eframe::egui::Pos2;
use eframe::egui::RawInput;
use eframe::egui::Rect;
use eframe::egui::Vec2;
use eframe::egui::pos2;
use eframe::egui::vec2;
use tokio::runtime::Builder;

fn pointer(pos: Pos2, pressed: bool) -> Vec<Event> {
    vec![
        Event::PointerMoved(pos),
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        },
    ]
}

fn frame(
    ctx: &Context,
    app: &mut AttachedReviewSession,
    size: Vec2,
    events: Vec<Event>,
    panels_only: bool,
) -> Rect {
    let mut area = Rect::NOTHING;
    let mut notice = None;
    ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..RawInput::default()
        },
        |ui| {
            if panels_only {
                app.side_panels(ui, &mut notice);
            } else {
                app.show_reader(ui, &mut notice, &mut false, &mut false);
            }
            area = ui.available_rect_before_wrap();
        },
    )
    .textures_delta
    .clear();
    assert!(notice.is_none(), "{notice:?}");
    area
}

fn drag(
    ctx: &Context,
    app: &mut AttachedReviewSession,
    size: Vec2,
    start: Pos2,
    end: Pos2,
    panels_only: bool,
) {
    let rev = app.state.view.view_revision;
    let draw = |app: &mut AttachedReviewSession, events| {
        frame(ctx, app, size, events, panels_only);
    };
    draw(app, vec![Event::PointerMoved(start)]);
    draw(app, pointer(start, true));
    draw(app, vec![Event::PointerMoved(end)]);
    assert_eq!(app.state.view.view_revision, rev);
    draw(app, pointer(end, false));
    draw(app, vec![]);
    assert_eq!(app.state.view.view_revision, rev.next().unwrap());
}

#[test]
fn dragging_either_side_saves_once_and_a_narrow_frame_keeps_the_preferences() {
    let (_tmp, mut state) = markdown_fixture("# Title\n");
    state.set_drafts_visible(true, None).unwrap();
    let ctx = Context::default();
    theme::configure(&ctx);
    let runtime = Builder::new_current_thread().enable_all().build().unwrap();
    let _enter = runtime.enter();
    let mut app = AttachedReviewSession::attach(state, &ctx);
    let wide = vec2(1200., 760.);
    let area = frame(&ctx, &mut app, wide, vec![], true);
    assert!((area.left() - 264.).abs() < 2., "{area:?}");
    assert!((area.right() - 864.).abs() < 2., "{area:?}");
    drag(
        &ctx,
        &mut app,
        wide,
        pos2(area.left(), 380.),
        pos2(360., 380.),
        true,
    );
    drag(
        &ctx,
        &mut app,
        wide,
        pos2(area.right(), 380.),
        pos2(816., 380.),
        true,
    );
    let view = app.state.view.clone();
    assert!((view.split_ratios.explorer_ratio - 0.30).abs() < f32::EPSILON);
    assert!((view.split_ratios.comments_ratio - 0.32).abs() < f32::EPSILON);
    let narrow = frame(&ctx, &mut app, vec2(760., 460.), vec![], true);
    assert!(narrow.width() >= 384., "{narrow:?}");
    let restored = frame(&ctx, &mut app, wide, vec![], true);
    assert!((restored.left() - 360.).abs() < 2., "{restored:?}");
    assert!((restored.right() - 816.).abs() < 2., "{restored:?}");
    assert_eq!(app.state.view, view);
}

#[test]
fn markdown_drag_and_double_click_go_through_the_reader() {
    let (_tmp, mut state) = markdown_fixture("# Title\n\nText");
    state.set_explorer_visible(false, None).unwrap();
    state
        .set_render_mode(RenderMode::SplitMarkdown, None)
        .unwrap();
    let ctx = Context::default();
    theme::configure(&ctx);
    let runtime = Builder::new_current_thread().enable_all().build().unwrap();
    let _enter = runtime.enter();
    let mut app = AttachedReviewSession::attach(state, &ctx);
    let wide = vec2(1040., 760.);
    frame(&ctx, &mut app, wide, vec![], false);
    let end = pos2(390., 380.);
    drag(&ctx, &mut app, wide, pos2(520., 380.), end, false);
    assert!((app.state.view.split_ratios.source_ratio - 0.37).abs() < f32::EPSILON);
    let rev = app.state.view.view_revision;
    for pressed in [true, false, true, false] {
        frame(&ctx, &mut app, wide, pointer(end, pressed), false);
    }
    assert_eq!(app.state.view.view_revision, rev.next().unwrap());
    assert!((app.state.view.split_ratios.source_ratio - 0.50).abs() < f32::EPSILON);
}

#[test]
fn stacked_source_uses_height_and_a_new_revision_cancels_an_old_drag() {
    let ctx = Context::default();
    theme::configure(&ctx);
    let draw = |revision, events| {
        let mut result = None;
        ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(580., 500.))),
                events,
                ..RawInput::default()
            },
            |ui| {
                let ([source, preview], change) = markdown_panes::split(ui, Id::new(revision), 0.5);
                assert!(source.max_rect().bottom() < preview.max_rect().top());
                result = change.or(result);
            },
        )
        .textures_delta
        .clear();
        result
    };
    let start = pos2(140., 250.);
    let end = pos2(140., 180.);
    for id in [1, 2] {
        assert_eq!(draw(1, vec![]), None);
        assert_eq!(draw(1, pointer(start, true)), None);
        assert_eq!(draw(1, vec![Event::PointerMoved(end)]), None);
        assert_eq!(draw(id, pointer(end, false)), (id == 1).then_some(36));
    }
}
