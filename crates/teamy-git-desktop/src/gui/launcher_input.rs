//! Drive actual egui buttons, text fields and hit areas without a desktop window.
use super::FolderPicker;
use super::LauncherAction;
use super::LauncherScreen;
use super::PullPicker;
use super::SelectionList;
use super::theme;
use crate::domain::ChoiceAction;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker;
use crate::window_ipc::ChoiceRequest;
use eframe::egui::Context;
use eframe::egui::Event;
use eframe::egui::FullOutput;
use eframe::egui::Id;
use eframe::egui::Key;
use eframe::egui::Modifiers;
use eframe::egui::PointerButton;
use eframe::egui::Pos2;
use eframe::egui::RawInput;
use eframe::egui::Rect;
use eframe::egui::Shape;
use eframe::egui::Vec2;
use eframe::egui::ViewportId;
use eframe::egui::vec2;
use std::sync::Arc;
use teamy_git_github::GithubRepository;
use teamy_git_github::PullRef;
use teamy_git_github::PullSummary;
use tempfile::TempDir;

struct Launcher {
    ctx: Context,
    screen: LauncherScreen,
    size: Vec2,
}

impl Launcher {
    fn new(mode: LauncherMode, size: Vec2) -> Self {
        let ctx = Context::default();
        theme::configure(&ctx);
        let mut screen = LauncherScreen::default();
        screen.form.mode = mode;
        Self { ctx, screen, size }
    }

    fn frame(&mut self, events: Vec<Event>) -> (FullOutput, Option<LauncherAction>) {
        let rect = Rect::from_min_size(Pos2::ZERO, self.size);
        let mut input = RawInput {
            events,
            screen_rect: Some(rect),
            ..RawInput::default()
        };
        let viewport = input.viewports.entry(ViewportId::ROOT).or_default();
        viewport.native_pixels_per_point = Some(2.);
        viewport.inner_rect = Some(rect);
        viewport.focused = Some(true);
        let mut action = None;
        let mut output = self.ctx.run_ui(input, |ui| {
            if let Some(next) = self.screen.show(ui, &mut None, false) {
                action = Some(next);
            }
        });
        // This harness only needs shapes for locating controls.
        output.textures_delta.clear();
        (output, action)
    }

    fn text(&mut self, label: &str) -> Pos2 {
        self.frame(vec![]);
        self.frame(vec![])
            .0
            .shapes
            .iter()
            .find_map(|s| {
                if let Shape::Text(text) = &s.shape
                    && text.galley.text().contains(label)
                {
                    let pos = text.pos + text.galley.rect.center().to_vec2();
                    return s.clip_rect.contains(pos).then_some(pos);
                }
                None
            })
            .unwrap_or_else(|| panic!("missing visible {label:?} in {:?}", self.size))
    }

    fn click(&mut self, label: &str) -> Option<LauncherAction> {
        let pos = self.text(label);
        let events = |pressed| {
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]
        };
        assert!(self.frame(events(true)).1.is_none());
        self.frame(events(false)).1
    }

    fn key(&mut self, key: Key) -> Option<LauncherAction> {
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }])
        .1
    }
}

const LINK: &str = "https://github.com/TeamDman/teamy-docs/pull/4";

fn pulls(size: Vec2) -> Launcher {
    let mut ui = Launcher::new(LauncherMode::Github, size);
    ui.screen.form.github_url = LINK.into();
    let mut picker = PullPicker::new(GithubRepository::parse("TeamDman/teamy-docs").unwrap());
    let pull = |number: u64, title: &str, branch: &str| PullSummary {
        number,
        title: title.into(),
        state: "open".into(),
        draft: false,
        head: PullRef {
            sha: "a".repeat(40),
            label: format!("TeamDman:{branch}"),
        },
        base: PullRef {
            sha: "b".repeat(40),
            label: "TeamDman:main".into(),
        },
    };
    picker.append(vec![
        pull(8, "Another subject", "other"),
        pull(
            4,
            "Preserve Cursor Hero’s Windows UI Automation traversal findings",
            "docs/cursor-hero-uia",
        ),
    ]);
    ui.screen.picker = Some((LauncherPicker::Pulls, SelectionList::Pulls(picker)));
    ui
}

fn opened_four(ui: &mut Launcher, action: Option<LauncherAction>) {
    let Some(LauncherAction::Choices(request)) = action else {
        panic!("expected a pull request action")
    };
    assert_eq!(request.action, ChoiceAction::Open);
    assert_eq!(request.to.as_deref(), Some("4"));
    ui.screen.prepare_pull(&request).unwrap();
    assert_eq!(ui.screen.form.github_url, LINK);
    assert_eq!(ui.screen.picker_kind(), Some(LauncherPicker::Pulls));
}

#[test]
fn a_single_click_on_either_line_opens_the_clicked_pr_even_when_already_pasted() {
    for size in [vec2(1180., 760.), vec2(760., 460.)] {
        for label in ["Preserve Cursor Hero", "docs/cursor-hero-uia"] {
            let mut ui = pulls(size);
            let action = ui.click(label);
            opened_four(&mut ui, action);
        }
    }
}

#[test]
fn the_selected_pull_survives_a_failed_lookup_and_opens_from_the_filter() {
    let mut ui = pulls(vec2(1180., 760.));
    ui.frame(vec![]);
    ui.frame(vec![Event::Text("cursor main".into())]);
    let before = ui.screen.choice_snapshot().unwrap();
    assert_eq!(before.match_count, 1);
    assert!(
        ui.screen
            .prepare_pull(&ChoiceRequest {
                to: Some("8".to_string()),
                action: ChoiceAction::Open,
                ..ChoiceRequest::default()
            })
            .is_err()
    );
    assert_eq!(ui.screen.choice_snapshot(), Some(before));
    let action = ui.key(Key::Enter);
    opened_four(&mut ui, action);
}

#[test]
fn arrow_keys_and_the_primary_button_use_the_same_pr() {
    let mut ui = pulls(vec2(760., 460.));
    ui.frame(vec![]);
    ui.key(Key::ArrowDown);
    let action = ui.click("Open PR #4");
    opened_four(&mut ui, action);
}

#[test]
fn paste_and_enter_after_clicking_github_opens_a_link_or_browses_a_repo() {
    for size in [vec2(1180., 760.), vec2(760., 460.)] {
        for input in [
            LINK,
            "TeamDman/teamy-docs#4",
            "TeamDman/teamy-docs",
            "https://github.com/TeamDman/teamy-docs/pulls?q=is%3Apr",
            "https://example.com/a/b/pull/4",
        ] {
            let mut ui = Launcher::new(LauncherMode::Commits, size);
            assert!(ui.click("GitHub").is_none());
            assert_eq!(ui.screen.form.mode, LauncherMode::Github);
            assert!(
                ui.ctx
                    .memory(|m| m.has_focus(Id::new("github-review-input")))
            );
            assert!(ui.frame(vec![Event::Paste(input.into())]).1.is_none());
            assert_eq!(ui.screen.form.github_url, input);
            let action = ui.key(Key::Enter);
            match input {
                LINK | "TeamDman/teamy-docs#4" => {
                    assert!(matches!(action, Some(LauncherAction::Open)));
                }
                bad if bad.contains("example.com") => assert!(action.is_none()),
                _ => assert!(matches!(
                    action,
                    Some(LauncherAction::Pick(LauncherPicker::Pulls))
                )),
            }
        }
    }
}

#[test]
fn exact_pr_numbers_and_links_never_open_a_partial_or_different_repository_match() {
    let mut ui = pulls(vec2(1180., 760.));
    let Some((_, SelectionList::Pulls(picker))) = &mut ui.screen.picker else {
        unreachable!()
    };
    let mut similar = picker.items[1].clone();
    similar.number = 40;
    picker.append(vec![similar]);
    for query in ["#4", LINK, "TeamDman/teamy-docs#4", "#4 cursor"] {
        picker.list.query = query.into();
        picker.filter();
        assert_eq!(picker.list.indices, [1], "{query}");
    }
    picker.list.query = "TeamDman/another#4".into();
    picker.filter();
    assert_eq!(picker.current_link(), None);
    assert!(ui.key(Key::Enter).is_none());
}

#[test]
fn a_pasted_pr_offers_both_direct_open_and_browsing() {
    for size in [vec2(1180., 760.), vec2(760., 460.)] {
        let mut ui = Launcher::new(LauncherMode::Github, size);
        ui.screen.form.github_url = LINK.into();
        assert!(matches!(ui.click("Open PR #4"), Some(LauncherAction::Open)));
        assert!(matches!(
            ui.click("Browse PRs"),
            Some(LauncherAction::Pick(LauncherPicker::Pulls))
        ));
        assert_eq!(ui.screen.form.github_url, LINK);
    }
}

#[test]
fn drive_buttons_send_a_root_path_without_accepting_either_side() {
    let dir = TempDir::new().unwrap();
    for size in [vec2(1180., 760.), vec2(760., 460.)] {
        let mut ui = Launcher::new(LauncherMode::Folders, size);
        let mut picker = FolderPicker::load(dir.path(), false).unwrap();
        Arc::make_mut(&mut picker.report).drives =
            ('C'..='K').map(|letter| format!("{letter}:\\")).collect();
        ui.screen.picker = Some((
            LauncherPicker::BaseFolder,
            SelectionList::Folders(Box::new(picker)),
        ));
        let drive = if dir.path().starts_with(r"K:\") {
            "D:"
        } else {
            "K:"
        };
        let Some(LauncherAction::Choices(request)) = ui.click(drive) else {
            panic!("expected a drive button to navigate")
        };
        assert_eq!(request.path, Some(format!("{drive}\\")));
        assert_eq!(request.action, ChoiceAction::Current);
        assert!(ui.screen.form.base_folder.is_empty() && ui.screen.form.head_folder.is_empty());
    }
}
