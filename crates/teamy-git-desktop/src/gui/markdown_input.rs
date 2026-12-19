use super::LinkPicker;
use super::MarkdownClick;
use super::ReviewBody;
use super::ReviewWindowState;
use super::test_review::markdown_fixture;
use super::test_review::reference_fixture;
use super::theme;
use crate::domain::DiffLayout;
use crate::domain::DiffSide;
use crate::domain::DiffUpdate;
use crate::domain::RenderMode;
use crate::domain::SourceTarget;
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
use eframe::egui::Vec2;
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
) -> Option<MarkdownClick> {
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
    assert_eq!(
        click(&ctx, &mut state, point(11), command),
        Some(MarkdownClick::Link(1))
    );
    assert_eq!(
        click(&ctx, &mut state, point(12), command),
        Some(MarkdownClick::Link(2))
    );
    assert_eq!(click(&ctx, &mut state, point(17), command), None);
}

fn drag_text(ctx: &Context, state: &mut ReviewWindowState, line: &str, target: &str) {
    let mut output = ctx.run_ui(input(vec![], Modifiers::NONE), |ui| {
        ReviewBody::show(ui, state);
    });
    output.textures_delta.clear();
    let text = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.text() == line => Some(t),
            _ => None,
        })
        .expect("the expected row is painted");
    let point = |i: usize| {
        let (row, glyph) = text
            .galley
            .rows
            .iter()
            .flat_map(|row| row.glyphs.iter().map(move |glyph| (row, glyph)))
            .nth(i)
            .unwrap();
        text.pos + row.pos.to_vec2() + vec2(glyph.pos.x + 0.5, glyph.logical_rect().center().y)
    };
    let start = line.split_once(target).unwrap().0.chars().count();
    let from = point(start);
    let to = point(start + target.chars().count());
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    for events in [
        vec![Event::PointerMoved(from), button(from, true)],
        vec![Event::PointerMoved(to)],
        vec![button(to, false)],
    ] {
        ctx.run_ui(input(events, Modifiers::NONE), |ui| {
            ReviewBody::show(ui, state);
        })
        .textures_delta
        .clear();
    }
}

#[test]
fn selecting_a_removed_word_uses_the_original_blob_in_both_diff_layouts() {
    use super::test_review::markdown_change;
    let old = "π 🦀 original line";
    let before = format!("First\r\n{old}\r\nTail\r\n");
    let new = "λ 🦀 replacement line";
    let after = format!("First\r\n{new}\r\nTail\r\n");
    for layout in [DiffLayout::Unified, DiffLayout::Split] {
        let (_tmp, mut state) = markdown_change(Some(&before), &after);
        state
            .set_render_mode(RenderMode::PlainSource, None)
            .unwrap();
        state
            .set_diff(
                DiffUpdate {
                    layout: Some(layout),
                    ..DiffUpdate::default()
                },
                state.view.view_revision,
            )
            .unwrap();
        let ctx = Context::default();
        theme::configure(&ctx);
        drag_text(&ctx, &mut state, new, "replacement");
        let selected = state.active_selection.as_ref().unwrap();
        assert_eq!(selected.side, DiffSide::Head);
        assert_eq!(
            selected.byte_range.slice_utf8(&after).unwrap(),
            "replacement"
        );
        drag_text(&ctx, &mut state, old, "original");
        let selected = state.active_selection.as_ref().unwrap();
        assert_eq!(selected.side, DiffSide::Base);
        assert_eq!(selected.byte_range.slice_utf8(&before).unwrap(), "original");
        assert_eq!(
            Some(&selected.blob_id),
            state.current_file().unwrap().base_blob_id.as_ref()
        );
        state.editor.start_new(selected.clone());
        state.editor.body = "Review the removed text".into();
        state.editor.changed();
        state.save_draft().unwrap();
        let draft = &state.session.drafts[0];
        assert_eq!(draft.side, DiffSide::Base);
        state.open_draft_in_editor(draft.draft_id.clone()).unwrap();
        let location = state.source_position().unwrap();
        assert_eq!(
            (location.side, location.base_line, location.column),
            (Some(DiffSide::Base), Some(2), Some(5))
        );
    }
}

#[test]
fn drag_a_raw_link_destination_after_multibyte_text() {
    let raw = "café [**Read** me](b.md) after";
    let source = format!("# Title\r\n\r\n{raw}\r\n");
    let (_tmp, mut state) = markdown_fixture(&source);
    state
        .set_render_mode(RenderMode::PlainSource, None)
        .unwrap();
    let ctx = Context::default();
    theme::configure(&ctx);
    drag_text(&ctx, &mut state, raw, "b.md");
    let selected = state.active_selection.as_ref().unwrap();
    assert_eq!(selected.byte_range.start, source.find("b.md").unwrap());
    assert_eq!(selected.raw_source_slice, "b.md");
    assert_eq!(selected.rendered_quote, "b.md");
}

#[test]
fn both_panes_resolve_the_same_quote_and_keep_hidden_destinations_selectable() {
    let raw = "café [**Read** me](b.md) after";
    let source = format!("# Title\r\n\r\n{raw}\r\n");
    let (_tmp, mut state) = markdown_fixture(&source);
    state
        .set_render_mode(RenderMode::SplitMarkdown, None)
        .unwrap();
    let ctx = Context::default();
    theme::configure(&ctx);
    drag_text(&ctx, &mut state, raw, "Read");
    let raw_anchor = state.active_selection.clone().unwrap();
    assert_eq!(raw_anchor.byte_range.start, source.find("Read").unwrap());
    assert_eq!(raw_anchor.rendered_quote, "Read");
    drag_text(&ctx, &mut state, raw, "b.md");
    let hidden = state.active_selection.as_ref().unwrap();
    assert_eq!(hidden.raw_source_slice, "b.md");
    drag_text(&ctx, &mut state, "café Read me after", "Read");
    assert_eq!(state.active_selection.as_ref(), Some(&raw_anchor));
}

#[test]
fn a_visible_table_target_follows_reflow_but_manual_scrolling_wins() {
    let long = "A paragraph with some text repeated to exercise wrapping at different widths.\n\n"
        .repeat(24);
    let source = format!("{long}| Left | Right |\n| --- | --- |\n| α | Pinpoint |\n\n{long}");
    let (_tmp, mut state) = markdown_fixture(&source);
    state
        .set_render_mode(RenderMode::SplitMarkdown, None)
        .unwrap();
    state
        .jump(SourceTarget::Column {
            side: DiffSide::Head,
            line: 51,
            column: 7,
        })
        .unwrap();
    let ctx = Context::default();
    theme::configure(&ctx);
    let visible = |state: &mut ReviewWindowState, size: Vec2| {
        let mut raw = input(vec![], Modifiers::NONE);
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, size));
        let mut output = ctx.run_ui(raw, |ui| {
            ReviewBody::show(ui, state);
        });
        output.textures_delta.clear();
        output.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
            if t.galley.text() == "Pinpoint" && s.clip_rect.contains(t.pos + t.galley.rect.center().to_vec2())))
    };
    let wide = vec2(1140., 760.);
    let compact = vec2(440., 260.);
    assert!(visible(&mut state, wide), "wide jump");
    assert!(visible(&mut state, compact), "after stacking");
    assert!(visible(&mut state, wide), "after widening");
    state.markdown_position.offset = 0.;
    state.markdown_position.restore = true;
    assert!(!visible(&mut state, wide), "manual scroll to top");
    assert!(
        !visible(&mut state, compact),
        "keep the manually chosen position"
    );
}

#[test]
fn go_to_and_drag_inside_a_line_taller_than_the_source_view() {
    let phrase = "café sortable";
    let long = "Alpha text with tabs\tand spaces. ".repeat(120);
    let prefix = "Short\r\n".repeat(410);
    let raw = format!("{long} {phrase} {long}");
    let source = format!("{prefix}{raw}\r\nLast.");
    let (_tmp, mut state) = markdown_fixture(&source);
    state
        .set_render_mode(RenderMode::PlainSource, None)
        .unwrap();
    let ctx = Context::default();
    theme::configure(&ctx);
    for layout in [DiffLayout::Unified, DiffLayout::Split] {
        state
            .set_diff(
                DiffUpdate {
                    layout: Some(layout),
                    ..DiffUpdate::default()
                },
                state.view.view_revision,
            )
            .unwrap();
        state
            .jump(SourceTarget::Column {
                side: DiffSide::Head,
                line: 411,
                column: long.chars().count() + 2,
            })
            .unwrap();
        drag_text(&ctx, &mut state, &raw, phrase);
        let selected = state.active_selection.as_ref().unwrap();
        assert_eq!(selected.byte_range.start, source.find(phrase).unwrap());
        assert_eq!(selected.raw_source_slice, phrase);
        assert_eq!(state.source_position().unwrap().head_line, Some(411));
    }
}

#[test]
fn returning_to_a_wrapped_tab_preserves_the_visible_part_of_a_long_line() {
    use crate::domain::RepoRelativePath;
    use crate::domain::TabAction;
    let before = "一二三 ".repeat(56) + "\n";
    let phrase = "café and some words ".repeat(300);
    let (_tmp, mut state) = markdown_fixture(&(before.repeat(200) + &phrase));
    state
        .set_render_mode(RenderMode::PlainSource, None)
        .unwrap();
    let ctx = Context::default();
    theme::configure(&ctx);
    let draw = |state: &mut ReviewWindowState, width| {
        let mut raw = input(vec![], Modifiers::NONE);
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 380.)));
        ctx.run_ui(raw, |ui| {
            ReviewBody::show(ui, state);
        })
        .textures_delta
        .clear();
    };
    state
        .jump(SourceTarget::line(DiffSide::Head, 201, Some(2800)))
        .unwrap();
    draw(&mut state, 780.);
    assert!(state.navigator.wrapped_target_visible);
    let top = state.navigator.wrapped_top.unwrap();
    assert_eq!(top.0, 200);
    assert!(top.1 > 380.);
    let other = RepoRelativePath::parse("b.md").unwrap();
    for width in [780., 440.] {
        state.select_file(other.clone(), None).unwrap();
        draw(&mut state, width);
        assert_eq!(state.navigator.wrapped_top.unwrap().0, 0);
        state
            .tab(TabAction::Previous, state.view.view_revision)
            .unwrap();
        draw(&mut state, width);
        assert!(state.navigator.wrapped_target_visible);
        if width > 700. {
            let current = state.navigator.wrapped_top.unwrap();
            assert_eq!(current.0, top.0);
            assert!((current.1 - top.1).abs() < 1.);
        }
    }
}

#[test]
fn reference_wrap_preserves_a_citation_after_a_long_paragraph() {
    use super::PickerAction;
    use super::ReferenceViewer;
    use crate::domain::LineRange;
    use crate::domain::WordWrap;
    use crate::window_ipc::PreviewAction;

    let pad = "short\r\n".repeat(200);
    let source = format!(
        "{pad}{}\r\nPinpoint\r\n{pad}",
        "α very long line ".repeat(150)
    );
    let mut viewer = reference_fixture(&source, LineRange::new(202, 202).unwrap());
    let ctx = Context::default();
    theme::configure(&ctx);
    let frame = |viewer: &mut ReferenceViewer, size: Vec2, toggle: bool| {
        let mut raw = if toggle {
            input(
                vec![Event::Key {
                    key: Key::Z,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::ALT,
                }],
                Modifiers::ALT,
            )
        } else {
            input(vec![], Modifiers::NONE)
        };
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, size));
        let mut action = None;
        let mut output = ctx.run_ui(raw, |_| {
            if let Some(PickerAction::Preview(selected)) = viewer.show(&ctx) {
                action = Some(selected);
            }
        });
        output.textures_delta.clear();
        let visible = output.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
            if t.galley.text() == "Pinpoint" && s.clip_rect.contains(t.pos + t.galley.rect.center().to_vec2())));
        let gutter = output.shapes.iter().any(|s| {
            matches!(&s.shape, Shape::Text(t)
            if t.galley.text() == "202" && t.pos.x > 32. && s.clip_rect.contains(t.pos))
        });
        (visible && gutter, action)
    };
    let wide = vec2(1140., 760.);
    let compact = vec2(760., 460.);
    frame(&mut viewer, wide, false);
    assert!(frame(&mut viewer, wide, false).0, "initial focus");
    assert!(frame(&mut viewer, compact, false).0, "narrower source");
    assert_eq!(
        frame(&mut viewer, compact, true).1,
        Some(PreviewAction::SetWrap(WordWrap::Off))
    );
    viewer.set_wrap(WordWrap::Off);
    assert!(frame(&mut viewer, compact, false).0, "unwrapped");
    viewer.set_wrap(WordWrap::On);
    assert!(frame(&mut viewer, compact, false).0, "wrapped");
    assert!(frame(&mut viewer, wide, false).0, "wider source");
}

#[test]
fn a_reference_line_field_handles_enter_and_escape_inside_the_modal() {
    use super::PickerAction;
    use super::ReferenceViewer;
    use crate::domain::LineRange;
    use crate::window_ipc::PreviewAction;
    let citation = LineRange::new(2, 4).unwrap();
    let mut viewer = reference_fixture(&"paragraph\n\n".repeat(20), citation);
    let ctx = Context::default();
    theme::configure(&ctx);
    let frame = |viewer: &mut ReferenceViewer, events: Vec<Event>, modifiers: Modifiers| {
        let mut action = None;
        ctx.run_ui(input(events, modifiers), |_| {
            if let Some(PickerAction::Preview(selected)) = viewer.show(&ctx) {
                action = Some(selected);
            }
        })
        .textures_delta
        .clear();
        action
    };
    let go = Event::Key {
        key: Key::G,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    };
    frame(&mut viewer, vec![], Modifiers::NONE);
    assert_eq!(
        frame(&mut viewer, vec![go.clone()], Modifiers::COMMAND),
        None
    );
    frame(
        &mut viewer,
        vec![Event::Text("#L16-L18".into())],
        Modifiers::NONE,
    );
    let range = LineRange::new(16, 18).unwrap();
    assert_eq!(
        frame(&mut viewer, vec![key(Key::Enter)], Modifiers::NONE),
        Some(PreviewAction::GoTo(range))
    );
    viewer.go_to(range).unwrap();
    assert_eq!(viewer.snapshot().citation, Some(citation));
    assert_eq!(viewer.snapshot().focus, Some(range));
    frame(&mut viewer, vec![go], Modifiers::COMMAND);
    assert_eq!(
        frame(&mut viewer, vec![key(Key::Escape)], Modifiers::NONE),
        None
    );
    assert_eq!(viewer.snapshot().focus, Some(range));
    viewer.reveal().unwrap();
    assert_eq!(viewer.snapshot().focus, Some(citation));
}

#[test]
fn one_click_reveals_the_original_line_and_back_restores_the_preview() {
    use super::test_review::markdown_change;

    let (_tmp, mut state) = markdown_change(
        Some("# Example\n\nFirst line.\nSecond line.\n\nUnchanged.\n"),
        "# Example\n\nReplacement.\n\nUnchanged.\n",
    );
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut frame = ctx.run_ui(input(vec![], Modifiers::NONE), |ui| {
        ReviewBody::show(ui, &mut state);
    });
    frame.textures_delta.clear();
    let pos = frame
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Text(text) if text.galley.text().contains("Base 3–4") => {
                Some(text.pos + text.galley.rect.center().to_vec2())
            }
            _ => None,
        })
        .expect("deletion marker in the rendered document");
    let action = click(&ctx, &mut state, pos, Modifiers::NONE);
    assert_eq!(action, Some(MarkdownClick::Deletion(3)));
    let initial = state.view.view_revision;
    state.reveal_source(SourceTarget::Base(3), initial).unwrap();
    assert_eq!(state.view.render_mode, RenderMode::SplitMarkdown);
    assert_eq!(state.view.view_revision, initial.next().unwrap());
    assert_eq!(state.source_position().unwrap().base_line, Some(3));
    assert_eq!(state.markdown_position.deletion, Some(3));
    state.navigate(false, state.view.view_revision).unwrap();
    assert_eq!(state.view.render_mode, RenderMode::RenderedMarkdown);
    assert!(state.source_position().is_none());
    state.navigate(true, state.view.view_revision).unwrap();
    assert_eq!(state.markdown_position.deletion, Some(3));
}

#[test]
fn jumping_to_the_last_removed_line_reveals_a_trailing_marker_and_tracks_reflow() {
    use super::test_review::markdown_change;
    let current = "Unchanged paragraph.\n\n".repeat(90);
    let old = format!("{current}Old end.\nAnother old line.\n");
    let (_tmp, mut state) = markdown_change(Some(&old), &current);
    let ctx = Context::default();
    theme::configure(&ctx);
    let frame = |state: &mut ReviewWindowState, width| {
        let mut raw = input(vec![], Modifiers::NONE);
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 400.)));
        ctx.run_ui(raw, |ui| {
            ReviewBody::show(ui, state);
        })
        .textures_delta
        .clear();
    };
    state
        .reveal_source(SourceTarget::Base(182), state.view.view_revision)
        .unwrap();
    for width in [1200., 680., 950.] {
        frame(&mut state, width);
        assert_eq!(state.markdown_position.deletion, Some(182));
        assert!(state.markdown_position.deletion_visible);
        assert!(state.markdown_position.offset > 200.);
    }
    state.jump(SourceTarget::Head(1)).unwrap();
    frame(&mut state, 950.);
    assert_eq!(state.markdown_position.deletion, None);
    assert!(state.markdown_position.offset < 20.);
}

#[test]
fn preview_line_prompt_changes_layout_only_after_a_valid_enter() {
    use super::test_review::markdown_change;
    let (_tmp, mut state) = markdown_change(Some("# Before\n"), "# After\n");
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut notice = None;
    let mut enter = |state: &mut ReviewWindowState, value: &str| {
        state.navigator.prompt();
        for events in [
            vec![],
            vec![Event::Text(value.into())],
            vec![key(Key::Enter)],
        ] {
            ctx.run_ui(input(events, Modifiers::NONE), |ui| {
                ui.horizontal(|ui| state.source_controls(ui, &mut notice));
            })
            .textures_delta
            .clear();
        }
        notice.take()
    };
    let before = state.view.clone();
    assert!(enter(&mut state, "-108").is_some());
    assert_eq!(state.view, before);
    assert_eq!(enter(&mut state, "-1:3"), None);
    assert_eq!(state.view.render_mode, RenderMode::SplitMarkdown);
    let pos = state.source_position().unwrap();
    assert_eq!(
        (pos.base_line, pos.column, pos.side),
        (Some(1), Some(3), Some(DiffSide::Base))
    );
    assert_eq!(state.history.back.len(), 1);
}
