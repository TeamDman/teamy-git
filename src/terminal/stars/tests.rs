use super::picker::Action;
use super::picker::Picker;
use super::render;
use super::state::Screen;
use crossterm::event::KeyCode;
use crossterm::event::KeyEvent;
use crossterm::event::KeyEventKind;
use crossterm::event::KeyModifiers;
use ratatui::Terminal;
use ratatui::TerminalOptions;
use ratatui::Viewport;
use ratatui::backend::TestBackend;
use std::thread;
use std::time::Duration;
use std::time::Instant;
use teamy_git_github::stars::QuotaWait;
use teamy_git_github::stars::StarEvent;
use teamy_git_github::stars::StarProgress;
use teamy_git_github::stars::StarRecord;
use teamy_git_github::stars::StarTime;

fn item(id: u64, name: &str) -> StarRecord {
    StarRecord {
        id,
        full_name: format!("org/{name}"),
        url: format!("https://github.com/org/{name}"),
        language: Some("Rust".to_owned()),
        description: Some("Source explorer".to_owned()),
        topics: vec!["version-control".to_owned()],
        starred_at: StarTime::try_from("2026-12-01T00:00:00Z".to_owned()).unwrap(),
        observed_at: StarTime::now(),
    }
}

fn settle(picker: &mut Picker) {
    let start = Instant::now();
    while picker.matching {
        picker.tick();
        assert!(start.elapsed() < Duration::from_secs(5), "matcher timeout");
        thread::yield_now();
    }
}

fn ctrl(ch: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL)
}

fn display(screen: &Screen, width: u16, height: u16) -> String {
    let mut ui = Terminal::with_options(
        TestBackend::new(width, height),
        TerminalOptions {
            viewport: Viewport::Inline(height.min(15)),
        },
    )
    .unwrap();
    ui.draw(|f| render::draw(f, screen, 0)).unwrap();
    let buffer = ui.backend().buffer();
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn fuzzy_searches_metadata_and_keeps_a_selected_id_across_reordering_and_renames() {
    let mut p = Picker::new();
    let mut target = item(2, "garden");
    target.language = Some("Kotlin".to_owned());
    target.topics = vec!["beetroot".to_owned()];
    target.description = Some("Beautiful cherry orchard".to_owned());
    p.replace(vec![item(1, "fences"), target.clone(), item(3, "orchid")]);
    settle(&mut p);
    assert_eq!(p.count(), 3);
    p.key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE), 5);
    assert_eq!(p.current().unwrap().id, 2);
    target.full_name = "org/renamed".into();
    p.replace(vec![
        item(4, "added"),
        item(1, "fences"),
        target.clone(),
        item(3, "orchid"),
    ]);
    settle(&mut p);
    assert_eq!(p.current().unwrap().full_name, "org/renamed");
    for query in ["rnmd", "cherry", "beetroot", "kotlin"] {
        p.key(ctrl('u'), 5);
        p.insert(query);
        settle(&mut p);
        assert_eq!(p.count(), 1, "{query}");
        assert_eq!(p.current().unwrap().id, 2);
    }
    assert_eq!(p.key(ctrl('r'), 5), Action::Refresh);
    p.replace(vec![item(5, "foo"), target]);
    settle(&mut p);
    assert_eq!(p.query, "kotlin");
    assert_eq!(p.current().unwrap().id, 2);
    let mut key = ctrl('r');
    key.kind = KeyEventKind::Repeat;
    assert_eq!(p.key(key, 5), Action::None);
    key.kind = KeyEventKind::Release;
    assert_eq!(p.key(key, 5), Action::None);
    assert_eq!(p.key(ctrl('c'), 5), Action::Close);
}

#[test]
fn shows_real_requests_bounds_total_and_quota_then_discards_an_invalid_preview() {
    let mut screen = Screen::new("example".to_owned(), true, false, None);
    screen.update(StarEvent::Progress(StarProgress {
        requests: 2,
        page: 2,
        pages: Some(48),
        stars: 100,
        ..StarProgress::default()
    }));
    let initial = display(&screen, 80, 23);
    for needle in ["Page 2/48", "2 requests", "100/≤4800 stars"] {
        assert!(initial.contains(needle), "{initial}");
    }
    screen.update(StarEvent::Preview(vec![item(1, "fresh")]));
    screen.update(StarEvent::Waiting(QuotaWait::new(
        Duration::from_secs(3599),
        Some(StarTime::now()),
        48,
        48,
        Some(12),
    )));
    settle(screen.picker.as_mut().unwrap());
    let waiting = display(&screen, 80, 20);
    for needle in [
        "Unverified",
        "GitHub quota",
        "verification in 59:",
        "48 requests",
        "org/fresh",
    ] {
        assert!(waiting.contains(needle), "{waiting}");
    }
    screen.update(StarEvent::Progress(StarProgress {
        page: 47,
        requests: 2,
        stars: 4761,
        total: Some(4761),
        verifying: true,
        incremental: false,
        verified: 1,
        pages: Some(48),
        remaining: Some(10),
    }));
    let checking = display(&screen, 80, 22);
    assert!(
        checking.contains("Verifying 1/48")
            && checking.contains("50 requests")
            && checking.contains("4761/4761 stars"),
        "{checking}"
    );
    screen.failed("GitHub stars changed");
    settle(screen.picker.as_mut().unwrap());
    let failed = display(&screen, 80, 18);
    assert!(!failed.contains("org/fresh") && failed.contains("GitHub stars changed"));
    assert!(failed.contains("Ctrl+R"));
}

#[test]
fn escapes_untrusted_text_and_handles_narrow_viewports_and_empty_matches() {
    let mut screen = Screen::new("example".to_owned(), true, false, None);
    let mut record = item(10, "safe");
    record.description = Some("Hello\u{1b}[2J\n\u{202e}world".to_owned());
    screen.update(StarEvent::Preview(vec![record]));
    settle(screen.picker.as_mut().unwrap());
    for (w, h) in [(1, 1), (4, 3), (14, 5), (40, 9), (100, 20)] {
        let output = display(&screen, w, h);
        assert!(!output.contains(['\u{1b}', '\u{202e}']));
    }
    let picker = screen.picker.as_mut().unwrap();
    picker.insert(&"🦀".repeat(400));
    settle(picker);
    assert_eq!(picker.query.chars().count(), 256);
    assert_eq!(picker.count(), 0);
    assert!(display(&screen, 32, 10).contains("No matches"));
}

#[test]
fn enter_waits_for_the_latest_search_and_can_be_superseded() {
    let mut picker = Picker::new();
    picker.replace(vec![item(1, "first"), item(2, "needle")]);
    settle(&mut picker);
    assert_eq!(picker.current().unwrap().id, 1);
    picker.insert("needle");
    let action = picker.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), 5);
    assert_eq!(picker.resolve(action), Action::None);
    settle(&mut picker);
    assert_eq!(picker.resolve(Action::None), Action::Accept);
    assert_eq!(picker.current().unwrap().id, 2);
    assert_eq!(picker.resolve(Action::None), Action::None);

    picker.insert("xyz");
    assert_eq!(picker.resolve(Action::Accept), Action::None);
    picker.key(ctrl('u'), 5);
    settle(&mut picker);
    assert_eq!(picker.resolve(Action::None), Action::None);
    picker.insert("missing");
    assert_eq!(picker.resolve(Action::Accept), Action::None);
    settle(&mut picker);
    assert_eq!(picker.resolve(Action::None), Action::None);
}

#[test]
fn topic_fallback_cannot_print_control_sequences() {
    let mut screen = Screen::new("example".to_owned(), true, false, None);
    let mut record = item(1, "safe");
    record.description = None;
    record.topics = vec!["topic\u{1b}[2J\u{202e}".to_owned()];
    screen.update(StarEvent::Preview(vec![record]));
    settle(screen.picker.as_mut().unwrap());
    let output = display(&screen, 90, 15);
    assert!(output.contains("topic"));
    assert!(!output.contains(['\u{1b}', '\u{202e}']));
}

#[test]
fn a_restored_checkpoint_shows_the_total_before_the_first_live_request() {
    for browse in [true, false] {
        let mut screen = Screen::new("example".to_owned(), browse, false, None);
        screen.update(StarEvent::Progress(StarProgress {
            stars: 4761,
            total: Some(4761),
            pages: Some(48),
            verifying: true,
            ..StarProgress::default()
        }));
        screen.update(StarEvent::Waiting(QuotaWait::new(
            Duration::from_secs(1234),
            Some(StarTime::now()),
            48,
            0,
            Some(12),
        )));
        let text = display(&screen, 80, if browse { 15 } else { 3 });
        assert!(
            text.contains("48 pages   4761 stars") && text.contains("0 requests"),
            "{text}"
        );
    }
}
#[test]
fn incremental_progress_does_not_promise_a_full_scan() {
    let mut view = Screen::new("example".to_owned(), true, false, None);
    view.update(StarEvent::Progress(StarProgress {
        requests: 1,
        page: 1,
        stars: 100,
        incremental: true,
        ..StarProgress::default()
    }));
    let text = display(&view, 80, 16);
    assert!(
        text.contains("Recent   Page 1") && text.contains("100 stars read"),
        "{text}"
    );
    assert!(!text.contains("≤") && !text.contains("1/?"));
}

#[test]
fn no_op_edits_keep_focus_and_alt_gr_never_triggers_a_shortcut() {
    let mut picker = Picker::new();
    picker.replace(vec![item(1, "first"), item(2, "second")]);
    settle(&mut picker);
    picker.key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE), 5);
    picker.key(ctrl('u'), 5);
    picker.key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE), 5);
    picker.insert("");
    assert!(!picker.pending());
    assert_eq!(picker.current().unwrap().id, 2);
    let printable = KeyEvent::new(
        KeyCode::Char('r'),
        KeyModifiers::CONTROL | KeyModifiers::ALT,
    );
    assert_eq!(picker.key(printable, 5), Action::None);
    if cfg!(windows) {
        assert_eq!(picker.query, "r");
    }
}

#[test]
fn a_large_reload_keeps_the_selected_repository_when_rank_changes() {
    let mut picker = Picker::new();
    picker.replace(vec![item(5000, "needle")]);
    picker.insert("ndl");
    settle(&mut picker);
    let mut rows: Vec<_> = (1..=4761).map(|i| item(i, &format!("ndl-{i}"))).collect();
    rows.push(item(5000, "needle-next"));
    picker.replace(rows);
    settle(&mut picker);
    assert_eq!(picker.count(), 4762);
    assert_eq!(picker.current().unwrap().id, 5000);
    assert_eq!(picker.current().unwrap().full_name, "org/needle-next");
}
#[test]
fn progress_counts_stay_visible_on_a_compact_terminal() {
    let mut view = Screen::new(
        "long-account-name-for-the-fixture".into(),
        true,
        false,
        None,
    );
    view.saved = Some(4761);
    view.update(StarEvent::Progress(StarProgress {
        page: 48,
        pages: Some(48),
        requests: 48,
        stars: 4761,
        total: Some(4761),
        ..StarProgress::default()
    }));
    let wide = display(&view, 80, 15);
    assert!(
        wide.contains("4761/4761 stars") && wide.contains("━"),
        "{wide}"
    );
    let compact = display(&view, 40, 15);
    assert!(
        compact.contains("48 req") && compact.contains("4761/4761 stars"),
        "{compact}"
    );
    view.update(StarEvent::Waiting(QuotaWait::new(
        Duration::from_secs(3600),
        Some(StarTime::now()),
        48,
        48,
        Some(12),
    )));
    let compact = display(&view, 40, 15);
    assert!(
        compact.contains("4761 stars") && compact.contains("48 req"),
        "{compact}"
    );
    let wide = display(&view, 80, 15);
    assert!(
        wide.contains("48 pages   4761 stars") && wide.contains("48 requests"),
        "{wide}"
    );
}
