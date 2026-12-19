use super::LinkPicker;
use super::ReviewBody;
use super::ReviewWindowState;
use super::test_review::markdown_fixture;
use super::theme;
use crate::window_ipc::LinkAction;
use eframe::egui::Context;
use eframe::egui::Event;
use eframe::egui::Key;
use eframe::egui::Modifiers;
use eframe::egui::PointerButton;
use eframe::egui::Pos2;
use eframe::egui::RawInput;
use eframe::egui::Rect;
use eframe::egui::Shape;
use eframe::egui::vec2;

fn input(mut events: Vec<Event>, modifiers: Modifiers) -> RawInput {
    events.insert(0, Event::ModifiersChanged(modifiers));
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760., 460.))),
        events,
        ..RawInput::default()
    }
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn typing_then_choosing_a_link_uses_the_original_document_number() {
    let (_tmp, state) = markdown_fixture("[Rust tests](a.md) [Git](#local) [Rust code](lib.rs)");
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut picker = LinkPicker::new(state.markdown().unwrap(), false, String::new());
    let mut result = None;
    for events in [
        vec![],
        vec![],
        vec![Event::Text("rust".into())],
        vec![key(Key::ArrowDown)],
        vec![key(Key::Enter)],
    ] {
        ctx.run_ui(input(events, Modifiers::NONE), |_| {
            if let Some(action) = picker.show(&ctx, &state) {
                result = Some(action);
            }
        })
        .textures_delta
        .clear();
    }
    assert_eq!(picker.snapshot().match_count, 2);
    assert_eq!(
        result,
        Some(LinkAction::Follow {
            number: 3,
            expected_view_revision: state.view.view_revision,
            repo: None,
        })
    );
}

#[test]
fn ctrl_enter_jumps_to_the_source_of_the_filtered_link() {
    let (_tmp, state) = markdown_fixture("[one](a.md) [two](b.md)");
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut picker = LinkPicker::new(state.markdown().unwrap(), false, "two".to_owned());
    let mut result = None;
    let command = Modifiers::CTRL | Modifiers::COMMAND;
    let enter = Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: command,
    };
    for events in [vec![], vec![], vec![enter]] {
        ctx.run_ui(input(events, command), |_| {
            if let Some(action) = picker.show(&ctx, &state) {
                result = Some(action);
            }
        })
        .textures_delta
        .clear();
    }
    assert_eq!(
        result,
        Some(LinkAction::Source {
            number: 2,
            expected_view_revision: state.view.view_revision
        })
    );
}

fn click(
    ctx: &Context,
    state: &mut ReviewWindowState,
    pos: Pos2,
    modifiers: Modifiers,
) -> Option<usize> {
    let mut hit = None;
    for pressed in [true, false] {
        let events = vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers,
            },
        ];
        ctx.run_ui(input(events, modifiers), |ui| {
            if let Some(link) = ReviewBody::show(ui, state) {
                hit = Some(link);
            }
        })
        .textures_delta
        .clear();
    }
    hit
}

#[test]
fn ctrl_click_targets_only_the_rendered_link_glyphs() {
    let (_tmp, mut state) = markdown_fixture("café [**Read** me](b.md)[Next](c.md) after");
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut output = ctx.run_ui(input(vec![], Modifiers::NONE), |ui| {
        ReviewBody::show(ui, &mut state);
    });
    output.textures_delta.clear();
    let text = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(text) if text.galley.text().contains("Next") => Some(text),
            _ => None,
        })
        .expect("the passage is painted");
    let row = &text.galley.rows[0];
    let point = |character: usize| {
        text.pos + row.pos.to_vec2() + row.glyphs[character].logical_rect().center().to_vec2()
    };
    let command = Modifiers::CTRL | Modifiers::COMMAND;
    assert_eq!(click(&ctx, &mut state, point(7), Modifiers::NONE), None);
    assert_eq!(click(&ctx, &mut state, point(3), command), None);
    assert_eq!(click(&ctx, &mut state, point(11), command), Some(1));
    assert_eq!(click(&ctx, &mut state, point(12), command), Some(2));
    assert_eq!(click(&ctx, &mut state, point(17), command), None);
}
