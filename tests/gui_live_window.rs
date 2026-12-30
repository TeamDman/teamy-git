use teamy_git::window_ipc::WindowDisplay;
#[path = "support/live_browse.rs"]
mod live_browse;
#[path = "support/live_choices.rs"]
mod live_choices;
#[path = "support/live_compare.rs"]
mod live_compare;
#[path = "support/live_content.rs"]
mod live_content;
#[path = "support/live_definitions.rs"]
mod live_definitions;
#[path = "support/live_diff.rs"]
mod live_diff;
#[path = "support/live_editor.rs"]
mod live_editor;
#[path = "support/live_eol.rs"]
mod live_eol;
#[path = "support/live_jars.rs"]
mod live_jars;
#[path = "support/live_links.rs"]
mod live_links;
#[path = "support/live_revisions.rs"]
mod live_revisions;
#[path = "support/live_sfml.rs"]
mod live_sfml;
#[path = "support/live_tree.rs"]
mod live_tree;
use facet::Facet;
use sha2::Digest;
use sha2::Sha256;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Child;
use std::process::Command;
use std::process::Output;
use std::process::Stdio;
use std::thread;
use std::time::Duration;
use std::time::Instant;
use teamy_git::domain::LauncherMode;
use teamy_git::domain::LauncherPicker;
use teamy_git::domain::StateProvenance;
use teamy_git::operations::*;
use teamy_git::window_ipc::LiveWindowSnapshot;
use teamy_git::window_ipc::WindowCaptureReport;
use teamy_git::window_ipc::WindowListReport;
use teamy_git::window_ipc::WindowState;
use teamy_git_fixtures::commit;
use teamy_git_fixtures::init;
use teamy_git_fixtures::snapshot;
use tempfile::TempDir;

// A new headless Portal Shell uses Azure Light, including its selection and
// warning fills. Check specific solid pixels so blank or unpainted UI fails.
const SHELL_ACCENT: [u8; 3] = [0, 120, 212];
const SHELL_SELECTION: [u8; 3] = [219, 236, 250];
const SHELL_WARNING: [u8; 3] = [154, 96, 0];

struct Desktop(Child);
impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn cli(root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_teamy-git"));
    cmd.current_dir(root)
        .env("TEAMY_GIT_HOME", root.join("home"))
        .env("TEAMY_GIT_CACHE", root.join("cache"))
        .env_remove("RUST_LOG")
        .args(["--output-format", "json"]);
    cmd
}
fn run(root: &Path, args: &[&str]) -> Output {
    let mut child = cli(root)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if args.contains(&"--body-stdin") {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(b"Local note")
            .unwrap();
    }
    child.wait_with_output().unwrap()
}
fn json<T: Facet<'static>>(root: &Path, args: &[&str]) -> T {
    let out = run(root, args);
    assert!(
        out.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    facet_json::from_str(&String::from_utf8(out.stdout).unwrap()).unwrap()
}
fn prepare(
    root: &Path,
    repo: &Path,
    base: &str,
    head: &str,
) -> (ReviewOpenReport, DraftDetail, ViewShowReport) {
    let opened: ReviewOpenReport = json(
        root,
        &[
            "review",
            "open",
            "--repo",
            repo.to_str().unwrap(),
            "--base",
            base,
            "--head",
            head,
        ],
    );
    let id = opened.session_id.as_str();
    let files: FilesListReport = json(root, &["files", "list", "--session", id]);
    assert_eq!(files.files.len(), 2);
    let blob = files.files[0].head_blob_id.as_ref().unwrap().as_str();
    let created: DraftCreateReport = json(
        root,
        &[
            "draft",
            "create",
            "--session",
            id,
            "--path",
            "a.md",
            "--blob-id",
            blob,
            "--byte-start",
            "2",
            "--byte-end",
            "7",
            "--if-revision",
            "1",
            "--body-stdin",
        ],
    );
    let detail: DraftDetail = json(
        root,
        &[
            "draft",
            "get",
            "--session",
            id,
            "--draft",
            created.draft.draft_id.as_str(),
        ],
    );
    assert_eq!(detail.body, "Local note");
    assert_eq!(detail.anchor.raw_source_slice, "Title");
    let second = json(root, &["view", "open", "--session", id, "--view", "second"]);
    (opened, detail, second)
}
fn empty_window(root: &Path) -> Desktop {
    Desktop(cli(root).args(["gui", "--headless"]).spawn().unwrap())
}

fn launch(root: &Path, id: &str) -> (Desktop, String) {
    let gui = Desktop(
        cli(root)
            .args(["review", "gui", "--headless", "--session", id])
            .spawn()
            .unwrap(),
    );
    registered(root, gui)
}
fn registered(root: &Path, mut gui: Desktop) -> (Desktop, String) {
    let start = Instant::now();
    loop {
        assert!(
            gui.0.try_wait().unwrap().is_none(),
            "GUI exited during startup"
        );
        let list: WindowListReport = json(root, &["window", "list"]);
        if let Some(entry) = list.windows.first() {
            assert_eq!(entry.pid, gui.0.id());
            assert_ne!(entry.window_id.as_str(), entry.pid.to_string());
            return (gui, entry.window_id.to_string());
        }
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "GUI did not register"
        );
        thread::sleep(Duration::from_millis(100));
    }
}
fn layout(root: &Path, id: &str, win: &str) {
    let show = ["window", "show", "--window", win];
    let initial: LiveWindowSnapshot = json(root, &show);
    assert_eq!(
        initial.provenance,
        StateProvenance::Live {
            window_id: win.into()
        }
    );
    assert_eq!(initial.state.review().unwrap().session_id.as_str(), id);
    assert_eq!(initial.state.review().unwrap().view_id.as_str(), "default");
    assert_eq!(initial.state.review().unwrap().session_revision.value(), 2);
    assert!(
        initial.viewport_width_px > 0
            && initial.viewport_height_px > 0
            && initial.pixels_per_point > 0.
    );
    let hidden: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "explorer",
            "set",
            "--window",
            win,
            "--visibility",
            "hide",
            "--if-revision",
            "1",
        ],
    );
    assert!(!hidden.explorer_visible);
    assert_eq!(hidden.state.review().unwrap().view_revision.value(), 2);
    let selected: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "select-file",
            "--window",
            win,
            "--path",
            "b.md",
            "--if-revision",
            "2",
        ],
    );
    let live: LiveWindowSnapshot = json(root, &show);
    assert_eq!(live, selected);
    assert_eq!(live.state.review().unwrap().view_revision.value(), 3);
    assert_eq!(live.selected_file.as_ref().unwrap().as_str(), "b.md");
    assert!(!live.explorer_visible);
    let saved: ViewShowReport = json(root, &["view", "show", "--session", id]);
    assert_eq!(saved.selected_file, live.selected_file);
    assert_eq!(
        saved.view_revision,
        live.state.review().unwrap().view_revision
    );
    assert_eq!(saved.explorer_visible, live.explorer_visible);
    assert_eq!(saved.open_tabs, live.open_tabs);
}
fn capture(root: &Path, win: &str, file: &str) -> WindowCaptureReport {
    let args = ["window", "capture", "--window", win, "--out", file];
    let shot: WindowCaptureReport = json(root, &args);
    let path = root.join(file);
    let bytes = fs::read(&path).unwrap();
    assert_eq!(shot.sha256, format!("{:x}", Sha256::digest(&bytes)));
    assert!(shot.width_px > 0 && shot.height_px > 0 && shot.pixels_per_point > 0.);
    let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).unwrap();
    assert_eq!(
        (image.width(), image.height()),
        (shot.width_px, shot.height_px)
    );
    assert!(!run(root, &args).status.success());
    assert!(bytes == fs::read(path).unwrap());
    assert_eq!(shot.window_id.as_str(), win);
    shot
}

fn check_resize(
    root: &Path,
    win: &str,
    width: &str,
    height: &str,
    file: &str,
) -> WindowCaptureReport {
    let args = [
        "window", "resize", "--window", win, "--width", width, "--height", height,
    ];
    let mut invalid = args;
    invalid[5] = "1";
    assert!(!run(root, &invalid).status.success());
    let resized: LiveWindowSnapshot = json(root, &args);
    let shot = capture(root, win, file);
    assert_eq!(shot.width_px, resized.viewport_width_px);
    assert_eq!(shot.height_px, resized.viewport_height_px);
    for (actual, requested) in [(shot.width_px, width), (shot.height_px, height)] {
        let expected = f64::from(resized.pixels_per_point) * requested.parse::<f64>().unwrap();
        assert!(
            (f64::from(actual) - expected).abs() <= 1.0,
            "expected {expected}px, got {actual}px"
        );
    }
    shot
}

#[test]
fn scaled_offscreen_capture_uses_physical_pixels_and_repeats() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    for args in [
        &["gui", "--headless", "--scale-percent", "99"][..],
        &["gui", "--headless", "--scale-percent", "401"],
        &["review", "gui", "--headless", "--scale-percent", "0"],
    ] {
        let result = run(root, args);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("100 and 400"));
    }
    let gui = Desktop(
        cli(root)
            .args(["gui", "--headless", "--scale-percent", "125"])
            .spawn()
            .unwrap(),
    );
    let (gui, win) = registered(root, gui);
    let shot = capture(root, &win, "original.png");
    assert_eq!(shot.display, WindowDisplay::Headless);
    assert_eq!((shot.width_px, shot.height_px), (1475, 950));
    let second = capture(root, &win, "repeat.png");
    assert_eq!(shot.sha256, second.sha256);
    let image = image::open(root.join("original.png")).unwrap().into_rgba8();
    assert!(image.pixels().all(|p| p[3] == 255));
    assert!(image.pixels().filter(|p| p.0[..3] == SHELL_ACCENT).count() > 100);
    let smaller = check_resize(root, &win, "761", "463", "new.png");
    assert_eq!((smaller.width_px, smaller.height_px), (951, 579));
    let _: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    await_exit(gui, root, &win);
}

#[test]
fn hotkeys_cli_and_editor_replacements_reach_an_open_headless_palette() {
    use teamy_git_review::hotkeys::HotkeyReport;
    use teamy_git_review::store::AtomicFileWriter;

    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (gui, win) = registered(root, empty_window(root));
    let first: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "commands",
            "--window",
            &win,
            "--query",
            "Find repository",
        ],
    );
    let wait_for = |expected: Option<&str>| {
        let start = Instant::now();
        loop {
            let current: LiveWindowSnapshot = json(root, &["window", "show", "--window", &win]);
            assert_eq!(current.state, first.state);
            let palette = current
                .command_palette
                .expect("palette stayed open across changes");
            assert_eq!(palette.commands.len(), 1);
            let actual = palette.commands[0].shortcut.as_deref();
            if actual == expected {
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(8),
                "expected {expected:?} in open window, got {actual:?}"
            );
            thread::sleep(Duration::from_millis(120));
        }
    };
    wait_for(Some("Ctrl+P"));
    let action = "workspace.findRepository";
    let report: HotkeyReport = json(
        root,
        &["hotkeys", "set", "--action", action, "--key", "Ctrl+J"],
    );
    wait_for(Some("Ctrl+J"));
    let path = root.join("home/keybindings.json");
    AtomicFileWriter::replace_atomically(&path, b"{").unwrap();
    thread::sleep(Duration::from_millis(800));
    wait_for(Some("Ctrl+J"));
    let corrected = br#"{"schema_version":1,"overrides":[{"action":"workspace.findRepository","keys":["Alt+J"]}]}"#;
    AtomicFileWriter::replace_atomically(&path, corrected).unwrap();
    wait_for(Some("Alt+J"));
    assert!(
        !run(
            root,
            &[
                "hotkeys",
                "reset",
                "--all",
                "--if-revision",
                &report.revision
            ]
        )
        .status
        .success()
    );
    assert_eq!(fs::read(&path).unwrap(), corrected);
    let _: HotkeyReport = json(root, &["hotkeys", "remove", "--action", action]);
    wait_for(None);
    let _: HotkeyReport = json(root, &["hotkeys", "reset", "--action", action]);
    wait_for(Some("Ctrl+P"));
    let _: LiveWindowSnapshot = json(root, &["window", "commands", "--window", &win, "--dismiss"]);
    close_window(gui, root, &win);
}

#[test]
fn empty_home_launcher_is_a_live_window() {
    let tmp = TempDir::new().unwrap();
    check_launcher(
        tmp.path(),
        empty_window(tmp.path()),
        WindowDisplay::Headless,
    );
}

#[test]
#[ignore = "opens a visible desktop window"]
fn native_no_arguments_launcher_is_a_live_window() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let gui = Desktop(
        Command::new(env!("CARGO_BIN_EXE_teamy-git"))
            .current_dir(root)
            .env("TEAMY_GIT_HOME", root.join("home"))
            .env("TEAMY_GIT_CACHE", root.join("cache"))
            .spawn()
            .unwrap(),
    );
    check_launcher(root, gui, WindowDisplay::Native);
}

fn check_launcher(root: &Path, gui: Desktop, display: WindowDisplay) {
    let (gui, win) = registered(root, gui);
    let live: LiveWindowSnapshot = json(root, &["window", "show", "--window", &win]);
    assert_eq!(live.pid, gui.0.id());
    assert_eq!(live.display, display);
    assert_eq!(
        live.state,
        WindowState::Launcher {
            saved_session_count: 0
        }
    );
    assert!(live.viewport_width_px > 0 && live.viewport_height_px > 0);
    assert!(live.selected_file.is_none() && live.open_tabs.is_empty());
    let launcher = check_resize(root, &win, "760", "460", "launcher.png");
    assert_eq!(launcher.display, display);
    assert_eq!(
        launcher.state,
        WindowState::Launcher {
            saved_session_count: 0
        }
    );
    assert_eq!(
        json::<SessionListReport>(root, &["session", "list"]).sessions,
        []
    );
    rejected_in_launcher(root, &win);
    check_commands(root, &win, &live, "launcher");
    let repo = root.join("source");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    fs::write(repo.join("test.md"), "Original").unwrap();
    let base = commit(&repo);
    fs::write(repo.join("test.md"), "# Attached in place").unwrap();
    let head = commit(&repo);
    let before = snapshot(&repo);
    check_picker_states(root, &win, &repo);
    check_github_form(root, &win);
    let opened: ReviewOpenReport = json(
        root,
        &[
            "review", "open", "--repo", "source", "--base", &base, "--head", &head,
        ],
    );
    let id = opened.session_id.as_str();
    let attached: LiveWindowSnapshot = json(
        root,
        &["window", "attach", "--window", &win, "--session", id],
    );
    assert_eq!(
        attached.state.review().unwrap().session_id,
        opened.session_id
    );
    let listed: WindowListReport = json(root, &["window", "list"]);
    assert_eq!(listed.windows.len(), 1);
    let only = &listed.windows[0];
    assert_eq!(only.pid, gui.0.id());
    assert_eq!(only.display, display);
    assert_eq!(only.window_id.as_str(), win);
    assert_eq!(only.state, attached.state);
    let review = check_resize(root, &win, "900", "540", "reader.png");
    assert_eq!(review.state, attached.state);
    assert_eq!(review.display, display);
    assert_ne!(review.sha256, launcher.sha256);
    let resized = LiveWindowSnapshot {
        viewport_width_px: review.width_px,
        viewport_height_px: review.height_px,
        ..attached
    };
    check_commands(root, &win, &resized, "review");
    failed_switch_and_return(root, &win, id, &resized, &review);
    check_submit(root, &win, &repo);
    assert!(before == snapshot(&repo), "review changed the repository");
    close_window(gui, root, &win);
    assert!(
        !run(root, &["window", "show", "--window", &win])
            .status
            .success()
    );
    assert!(
        !run(
            root,
            &["window", "capture", "--window", &win, "--out", "closed.png"]
        )
        .status
        .success()
    );
    assert!(!root.join("closed.png").exists());
    assert_eq!(
        json::<WindowListReport>(root, &["window", "list"]).windows,
        []
    );
}
fn external_view_change(root: &Path, id: &str, win: &str) -> ViewShowReport {
    let saved: ViewShowReport = json(
        root,
        &[
            "view",
            "render-mode",
            "set",
            "--session",
            id,
            "--mode",
            "plain-source",
            "--if-revision",
            "3",
        ],
    );
    let start = Instant::now();
    loop {
        let live: LiveWindowSnapshot = json(root, &["window", "show", "--window", win]);
        if live.state.review().unwrap().view_revision == saved.view_revision {
            assert_eq!(live.render_mode, Some(saved.render_mode));
            return saved;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "watcher missed the view change"
        );
        thread::sleep(Duration::from_millis(120));
    }
}

fn close_window(gui: Desktop, root: &Path, win: &str) {
    let _: LiveWindowSnapshot = json(root, &["window", "close", "--window", win]);
    await_exit(gui, root, win);
}

#[cfg(windows)]
fn request_native_close(gui: &Desktop) {
    // Ask the native event loop to exit normally so both Drop handlers run.
    let status = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "if (!(Get-Process -Id $env:REVIEW_CHILD_PID).CloseMainWindow()) { exit 1 }",
        ])
        .env("REVIEW_CHILD_PID", gui.0.id().to_string())
        .status()
        .unwrap();
    assert!(status.success());
}

fn await_exit(mut gui: Desktop, root: &Path, win: &str) {
    let start = Instant::now();
    loop {
        if let Some(exit) = gui.0.try_wait().unwrap() {
            assert!(exit.success());
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "GUI failed to close"
        );
        thread::sleep(Duration::from_millis(100));
    }
    assert!(
        !root
            .join("home/runtime/windows")
            .join(format!("{win}.json"))
            .exists()
    );
}

#[test]
fn live_desktop_review() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    fs::write(repo.join("a.md"), "Old\n").unwrap();
    let base = commit(&repo);
    fs::write(repo.join("a.md"), "# Title\n\nA **passage**.\n").unwrap();
    fs::write(repo.join("b.md"), "# Other\n\nSecond file.\n").unwrap();
    let head = commit(&repo);
    let before = snapshot(&repo);
    let (opened, draft, second) = prepare(root, &repo, &base, &head);
    let id = opened.session_id.as_str();
    let (gui, win) = launch(root, id);
    layout(root, id, &win);
    assert_eq!(
        second,
        json(root, &["view", "show", "--session", id, "--view", "second"])
    );
    capture(root, &win, "live-shot.png");
    external_view_change(root, id, &win);
    check_source_navigation(root, &win);
    let saved = check_tabs(root, id, &win);
    close_window(gui, root, &win);
    assert!(
        !run(root, &["window", "show", "--window", &win])
            .status
            .success()
    );
    assert!(
        !run(
            root,
            &["window", "capture", "--window", &win, "--out", "stale.png"]
        )
        .status
        .success()
    );
    assert!(!root.join("stale.png").exists());
    assert_eq!(
        json::<WindowListReport>(root, &["window", "list"]).windows,
        []
    );
    assert_eq!(saved, json(root, &["view", "show", "--session", id]));
    assert_eq!(
        draft,
        json(
            root,
            &[
                "draft",
                "get",
                "--session",
                id,
                "--draft",
                draft.draft_id.as_str()
            ]
        )
    );
    let cache = root.join("cache");
    assert!(!cache.exists() || fs::read_dir(cache).unwrap().next().is_none());
    assert!(before == snapshot(&repo), "source or Git metadata changed");
}

fn check_tabs(root: &Path, id: &str, win: &str) -> ViewShowReport {
    let tab = ["window", "tab", "--window", win, "--action"];
    let invoke = |args: &[&str]| json::<LiveWindowSnapshot>(root, &[&tab[..], args].concat());
    let first = invoke(&["next", "--if-revision", "4"]);
    assert_eq!(first.selected_file.as_ref().unwrap().as_str(), "a.md");
    let last = invoke(&["previous", "--if-revision", "5"]);
    assert_eq!(last.selected_file.as_ref().unwrap().as_str(), "b.md");
    for args in [
        &["close", "--if-revision", "5"][..],
        &["close", "--if-revision", "6", "--path", "absent"],
        &["next", "--if-revision", "6", "--path", "a.md"],
    ] {
        assert!(!run(root, &[&tab[..], args].concat()).status.success());
    }
    assert_eq!(last, json(root, &["window", "show", "--window", win]));
    let closed = invoke(&["close", "--if-revision", "6"]);
    assert_eq!(closed.open_tabs.len(), 1);
    assert_eq!(closed.selected_file, first.selected_file);
    let empty = invoke(&["close-all", "--if-revision", "7"]);
    assert!(empty.open_tabs.is_empty() && empty.selected_file.is_none());
    assert!(empty.source_position.is_none());
    assert!(
        !run(root, &[&tab[..], &["close", "--if-revision", "8"]].concat())
            .status
            .success()
    );
    let restored: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "select-file",
            "--window",
            win,
            "--path",
            "b.md",
            "--if-revision",
            "8",
        ],
    );
    assert_eq!(restored.open_tabs.len(), 1);
    assert_eq!(restored.selected_file, last.selected_file);
    let saved: ViewShowReport = json(
        root,
        &[
            "view",
            "tab",
            "--session",
            id,
            "--action",
            "close",
            "--path",
            "b.md",
            "--if-revision",
            "9",
        ],
    );
    assert!(saved.open_tabs.is_empty() && saved.selected_file.is_none());
    saved
}

fn check_source_navigation(root: &Path, win: &str) {
    let jump = ["window", "jump", "--window", win];
    let line: LiveWindowSnapshot = json(root, &[&jump[..], &["--line", "3"]].concat());
    let pos = line.source_position.unwrap();
    assert_eq!(pos.head_line, Some(3));
    assert_eq!(pos.base_line, None);
    assert_eq!(pos.change, Some(1));
    let before = capture(root, win, "jumped.png");
    for extra in [
        &["--line", "0"][..],
        &["--line", "3", "--column", "0"],
        &["--line", "3", "--column", "999"],
        &["--column", "5"],
        &["--change", "next", "--column", "5"],
        &["--base-line", "1"],
        &["--change", "2"],
        &["--change", "next", "--line", "2"],
    ] {
        let output = run(root, &[&jump[..], extra].concat());
        assert!(!output.status.success());
    }
    let unchanged: LiveWindowSnapshot = json(root, &["window", "show", "--window", win]);
    assert_eq!(line, unchanged);
    let column: LiveWindowSnapshot = json(
        root,
        &[&jump[..], &["--line", "3", "--column", "1"]].concat(),
    );
    assert_eq!(column.source_position.unwrap().column, Some(1));
    assert_eq!(column.state, line.state);
    let next: LiveWindowSnapshot = json(root, &[&jump[..], &["--change", "next"]].concat());
    assert_eq!(next.source_position.unwrap().head_line, Some(1));
    assert_eq!(next.source_position.unwrap().column, None);
    assert_eq!(line.state, next.state);
    assert_ne!(before.sha256, capture(root, win, "first.png").sha256);
}

fn check_picker_states(root: &Path, win: &str, repo: &Path) {
    let repo = repo.to_str().unwrap();
    let launch = ["window", "launcher", "--window", win];
    let choose = |extra: &[&str]| {
        let cmd = [&launch[..], extra].concat();
        let live: LiveWindowSnapshot = json(root, &cmd);
        assert_eq!(live.window_id.as_str(), win);
        assert_eq!(
            live.state,
            WindowState::Launcher {
                saved_session_count: 0
            }
        );
        live
    };
    let added = run(root, &["workspace", "add", "--root", repo]);
    assert!(added.status.success());
    let paths = choose(&["--picker", "workspace"]);
    assert_eq!(paths.workspace_root_count, 1);
    assert_eq!(paths.matching_repositories, Some(1));
    assert_eq!(paths.launcher_picker, Some(LauncherPicker::Workspace));
    let empty = choose(&["--picker", "workspace", "--query", "not-a-project-12345"]);
    assert_eq!(empty.matching_repositories, Some(0));
    let removed = run(root, &["workspace", "remove", "--root", repo]);
    assert!(removed.status.success());
    assert_eq!(choose(&[]).workspace_root_count, 0);
    let revisions = choose(&[
        "--mode",
        "commits",
        "--repo",
        repo,
        "--picker",
        "head-revision",
    ]);
    assert_eq!(revisions.launcher_mode, Some(LauncherMode::Commits));
    assert_eq!(
        revisions.launcher_picker,
        Some(LauncherPicker::HeadRevision)
    );
    let shot = capture(root, win, "history.png");
    let folders = choose(&[
        "--mode",
        "folders",
        "--base",
        repo,
        "--picker",
        "base-folder",
    ]);
    assert_eq!(folders.launcher_mode, Some(LauncherMode::Folders));
    assert_eq!(folders.launcher_picker, Some(LauncherPicker::BaseFolder));
    assert_ne!(shot.sha256, capture(root, win, "folders.png").sha256);
    let rejected = run(
        root,
        &[
            "window",
            "launcher",
            "--window",
            win,
            "--picker",
            "head-revision",
        ],
    );
    assert!(!rejected.status.success());
    let same: LiveWindowSnapshot = json(root, &["window", "show", "--window", win]);
    assert_eq!(same.launcher_picker, folders.launcher_picker);
    assert_eq!(
        json::<SessionListReport>(root, &["session", "list"]).sessions,
        []
    );
}

fn check_github_form(root: &Path, win: &str) {
    let launcher = [
        "window", "launcher", "--window", win, "--mode", "github", "--url",
    ];
    let ready: LiveWindowSnapshot =
        json(root, &[&launcher[..], &["TeamDman/teamy-docs#4"]].concat());
    assert_eq!(ready.launcher_mode, Some(LauncherMode::Github));
    assert_eq!(ready.matching_pull_requests, None);
    let shot = capture(root, win, "github.png");
    assert_eq!(
        shot.state,
        WindowState::Launcher {
            saved_session_count: 0
        }
    );
    let invalid: LiveWindowSnapshot = json(
        root,
        &[&launcher[..], &["https://example.org/owner/project/pull/4"]].concat(),
    );
    assert!(
        !run(root, &["window", "submit", "--window", win])
            .status
            .success()
    );
    assert!(
        !run(
            root,
            &[&launcher[..], &["not_a_repo", "--picker", "pulls"]].concat()
        )
        .status
        .success()
    );
    let shown: LiveWindowSnapshot = json(root, &["window", "show", "--window", win]);
    assert_eq!(shown, invalid);
    assert!(!root.join("home/pulls").exists());
    assert_eq!(
        json::<SessionListReport>(root, &["session", "list"]).sessions,
        []
    );
}

fn check_commands(root: &Path, win: &str, before: &LiveWindowSnapshot, screen: &str) {
    let args = ["window", "commands", "--window", win];
    let with_query =
        |text: &str| json::<LiveWindowSnapshot>(root, &[&args[..], &["--query", text]].concat());
    let result = with_query("CTRL+P");
    assert_eq!(result.state, before.state);
    let palette = result.command_palette.unwrap();
    assert_eq!(palette.commands.len(), 1);
    assert_eq!(palette.selected_number, Some(1));
    let command = &palette.commands[0];
    assert_eq!(command.shortcut.as_deref(), Some("Ctrl+P"));
    assert!(command.unavailable.is_none());
    assert_eq!(
        command.cli,
        if before.state.review().is_some() {
            "window filter --query"
        } else {
            "window launcher --picker projects"
        }
    );
    let image = capture(root, win, &format!("{screen}-commands.png"));
    let clean: WindowCaptureReport = json(
        root,
        &[
            "window",
            "capture",
            "--window",
            win,
            "--out",
            &format!("{screen}-no-hints.png"),
            "--no-tooltips",
        ],
    );
    assert_eq!(clean.state, before.state);
    assert_eq!(clean.width_px, image.width_px);
    assert_eq!(clean.height_px, image.height_px);
    assert_eq!(
        json::<LiveWindowSnapshot>(root, &["window", "show", "--window", win])
            .command_palette
            .unwrap(),
        palette
    );
    assert_eq!(
        with_query("not a command")
            .command_palette
            .unwrap()
            .selected_number,
        None
    );
    let empty = capture(root, win, &format!("{screen}-commands-empty.png"));
    assert_ne!(image.sha256, empty.sha256);
    assert!(
        !run(root, &[&args[..], &["--query", "a", "--dismiss"]].concat())
            .status
            .success()
    );
    assert!(
        !run(root, &[&args[..], &["--query", &"a".repeat(129)]].concat())
            .status
            .success()
    );
    let closed: LiveWindowSnapshot = json(root, &[&args[..], &["--dismiss"]].concat());
    assert!(closed.command_palette.is_none());
    assert_eq!(closed.selected_file, before.selected_file);
    let reload: LiveWindowSnapshot = json(root, &["window", "reload", "--window", win]);
    assert_eq!(reload.state, before.state);
}

fn rejected_in_launcher(root: &Path, win: &str) {
    for command in [
        "export",
        "links",
        "browse",
        "preview --path a.md --if-revision 1",
        "comment --draft absent --if-revision 1",
        "editor --action discard --if-edit 1",
        "tab --action close --if-revision 1",
        "mark --path a.md --status reviewed --if-revision 1",
        "step --direction next --if-revision 1",
        "jump --change next",
        "class --class-view raw --if-revision 1",
        "class --cancel",
        "methods",
        "navigate --direction back --if-revision 1",
        "definition --outline",
        "checks",
        "find --text hello",
        "search --text hello",
        "filter --query readme",
        "drafts set --visibility show --if-revision 1",
        "select-file --path test.md --if-revision 1",
        "explorer set --visibility hide --if-revision 1",
        "explorer rows --range viewport",
        "explorer focus --if-revision 1",
        "layout set --source-percent 45 --if-revision 1",
        "render-mode set --mode plain-source --if-revision 1",
    ] {
        let mut args = vec!["window"];
        args.extend(command.split_ascii_whitespace());
        args.extend(["--window", win]);
        let result = run(root, &args);
        assert!(!result.status.success());
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(error.contains("no review attached"), "{error}");
    }
}
fn check_submit(root: &Path, win: &str, repo: &Path) {
    let submit = ["window", "submit", "--window", win];
    let launcher = ["window", "launcher", "--window", win];
    let filled =
        |extra: &[&str]| json::<LiveWindowSnapshot>(root, &[&launcher[..], extra].concat());
    let busy = filled(&[
        "--mode",
        "commits",
        "--repo",
        repo.to_str().unwrap(),
        "--picker",
        "head-revision",
    ]);
    assert!(!run(root, &submit).status.success());
    let invalid = filled(&["--head", "absent-ref", "--session", "from-form"]);
    assert_eq!(invalid.state, busy.state);
    assert!(!run(root, &submit).status.success());
    assert_eq!(invalid, json(root, &["window", "show", "--window", win]));
    let ready = filled(&[
        "--base",
        "HEAD^",
        "--head",
        "HEAD",
        "--pr",
        "4",
        "--merge-base",
        "HEAD^",
    ]);
    let attached: LiveWindowSnapshot = json(root, &submit);
    assert_eq!(attached.window_id, ready.window_id);
    assert_eq!(attached.pid, ready.pid);
    assert_eq!(
        attached.state.review().unwrap().session_id.as_str(),
        "from-form"
    );
    assert_eq!(attached.selected_file.unwrap().as_str(), "test.md");
    assert!(attached.pending_operation.is_none());
    assert_eq!(
        json::<SessionListReport>(root, &["session", "list"])
            .sessions
            .len(),
        2
    );
    assert!(!run(root, &submit).status.success());
    assert_eq!(
        json::<WindowListReport>(root, &["window", "list"])
            .windows
            .len(),
        1
    );
}

fn failed_switch_and_return(
    root: &Path,
    win: &str,
    id: &str,
    attached: &LiveWindowSnapshot,
    review: &WindowCaptureReport,
) {
    let failed = run(
        root,
        &[
            "window",
            "attach",
            "--window",
            win,
            "--session",
            id,
            "--view",
            "missing",
        ],
    );
    assert!(!failed.status.success());
    let shown: LiveWindowSnapshot = json(root, &["window", "show", "--window", win]);
    assert_eq!(&shown, attached);
    check_filter(root, win, attached);
    check_drafts_panel(root, win, id, attached);
    let back: LiveWindowSnapshot = json(root, &["window", "launcher", "--window", win]);
    assert_eq!(
        back.state,
        WindowState::Launcher {
            saved_session_count: 1
        }
    );
    assert_eq!(back.window_id, attached.window_id);
    let shot = capture(root, win, "sessions.png");
    assert_eq!(shot.state, back.state);
    assert_ne!(shot.sha256, review.sha256);
}

fn check_filter(root: &Path, win: &str, attached: &LiveWindowSnapshot) {
    let filtered: LiveWindowSnapshot = json(
        root,
        &[
            "window", "filter", "--window", win, "--query", "TEST.md", "--kind", "modified",
        ],
    );
    assert_eq!(filtered.matching_files, 1);
    assert_eq!(filtered.state, attached.state);
    let empty: LiveWindowSnapshot = json(
        root,
        &["window", "filter", "--window", win, "--kind", "added"],
    );
    assert_eq!(empty.matching_files, 0);
    assert_eq!(empty.selected_file, attached.selected_file);
    let clear: LiveWindowSnapshot = json(root, &["window", "filter", "--window", win]);
    assert_eq!(&clear, attached);
}

fn check_drafts_panel(root: &Path, win: &str, id: &str, attached: &LiveWindowSnapshot) {
    assert!(!attached.drafts_visible);
    let view_rev = attached
        .state
        .review()
        .unwrap()
        .view_revision
        .value()
        .to_string();
    let show = [
        "window",
        "drafts",
        "set",
        "--window",
        win,
        "--visibility",
        "show",
        "--if-revision",
        &view_rev,
    ];
    let live: LiveWindowSnapshot = json(root, &show);
    assert!(live.drafts_visible);
    assert!(!run(root, &show).status.success());
    let saved: ViewShowReport = json(root, &["view", "show", "--session", id]);
    assert!(saved.drafts_visible);
    assert_eq!(
        saved.view_revision,
        live.state.review().unwrap().view_revision
    );
    let hidden: ViewShowReport = json(
        root,
        &[
            "view",
            "drafts",
            "set",
            "--session",
            id,
            "--visibility",
            "hide",
            "--if-revision",
            &saved.view_revision.value().to_string(),
        ],
    );
    assert!(!hidden.drafts_visible);
}

#[test]
fn window_marks_and_steps_through_pending_files() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (opened, _) = live_editor::fixture(root);
    let id = opened.session_id.as_str();
    let (gui, win) = launch(root, id);
    let mark = [
        "window",
        "mark",
        "--window",
        &win,
        "--status",
        "reviewed",
        "--path",
        "a.md",
        "--if-revision",
        "2",
    ];
    let marked: LiveWindowSnapshot = json(root, &mark);
    let progress = marked.progress.unwrap();
    assert_eq!((progress.reviewed_count, progress.file_count), (1, 2));
    assert!(!run(root, &mark).status.success());
    let visible: LiveWindowSnapshot = json(
        root,
        &["window", "filter", "--window", &win, "--status", "pending"],
    );
    assert_eq!(visible.matching_files, 1);
    let remaining: FilesListReport = json(
        root,
        &["files", "list", "--session", id, "--status", "pending"],
    );
    assert_eq!(remaining.files.len(), 1);
    let next: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "step",
            "--window",
            &win,
            "--direction",
            "next",
            "--if-revision",
            &visible.state.review().unwrap().view_revision.to_string(),
        ],
    );
    assert_eq!(next.selected_file.as_ref(), Some(&remaining.files[0].path));
    let batch: SessionMarkReport = json(
        root,
        &[
            "session",
            "mark",
            "--session",
            id,
            "--status",
            "reviewed",
            "--path",
            "a.md",
            "--path",
            "b.md",
            "--if-revision",
            "3",
        ],
    );
    assert_eq!((batch.reviewed_count, batch.changed_count), (2, 1));
    let timer = Instant::now();
    loop {
        let state: LiveWindowSnapshot = json(root, &["window", "show", "--window", &win]);
        if state.matching_files == 0 {
            assert_eq!(state.progress.unwrap().reviewed_count, 2);
            break;
        }
        assert!(timer.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(75));
    }
    let _: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    await_exit(gui, root, &win);
}

#[test]
fn definitions_inspect_and_navigate_the_same_pinned_review() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("old")).unwrap();
    fs::create_dir(root.join("new")).unwrap();
    fs::write(root.join("new/A.java"), "class A {\n  void act() {}\n}\n").unwrap();
    fs::write(
        root.join("new/B.java"),
        "class B {\n  int n;\n  void act() {}\n}\n",
    )
    .unwrap();
    let opened: ReviewOpenReport = json(
        root,
        &["review", "folders", "--base", "old", "--head", "new"],
    );
    let id = opened.session_id.as_str();
    let matches: FilesDefinitionsReport = json(
        root,
        &["files", "definitions", "--session", id, "--symbol", "act"],
    );
    assert_eq!(matches.definitions.len(), 2);
    fs::write(root.join("new/B.java"), "moved on disk").unwrap();
    let (_gui, win) = launch(root, id);
    let command = ["window", "definition", "--window", &win];
    let lookup = |args: &[&str]| json::<LiveWindowSnapshot>(root, &[&command[..], args].concat());
    let reject =
        |args: &[&str]| assert!(!run(root, &[&command[..], args].concat()).status.success());
    reject(&["--pick", "1", "--if-revision", "1"]);
    reject(&["--symbol", "act", "--outline"]);
    reject(&["--rank"]);
    reject(&["--rank", "--symbol", "act"]);
    reject(&["--at-cursor"]);
    reject(&["--at-cursor", "--symbol", "act"]);
    assert_eq!(lookup(&[]).definition_picker.unwrap().match_count, 0);
    assert!(lookup(&["--dismiss"]).definition_picker.is_none());
    let results = lookup(&["--symbol", "act", "--if-revision", "1"]);
    let picker = results.definition_picker.unwrap();
    assert_eq!(picker.symbol.as_deref(), Some("act"));
    assert_eq!(picker.match_count, 2);
    assert_eq!(picker.files_searched, 2);
    assert_eq!(picker.selected_number, Some(1));
    assert!(!picker.ranked);
    reject(&["--rank"]);
    assert_eq!(results.state.review().unwrap().view_revision.value(), 1);
    reject(&["--pick", "0", "--if-revision", "1"]);
    reject(&["--pick", "2"]);
    reject(&["--pick", "3", "--if-revision", "1"]);
    reject(&["--pick", "2", "--if-revision", "99"]);
    let jump = lookup(&["--pick", "2", "--if-revision", "1"]);
    assert!(jump.definition_picker.is_none());
    let b = &matches.definitions[1];
    assert_eq!(jump.selected_file.as_ref(), Some(&b.path));
    assert_eq!(
        jump.source_position.unwrap().column,
        Some(b.declaration.column)
    );
    assert_eq!(
        jump.source_position.unwrap().head_line,
        Some(b.declaration.line)
    );
    let revision = jump
        .state
        .review()
        .unwrap()
        .view_revision
        .value()
        .to_string();
    let at_name = lookup(&["--at-cursor"]).definition_picker.unwrap();
    assert_eq!(at_name.symbol.as_deref(), Some("act"));
    assert_eq!(at_name.match_count, 2);
    let outline = lookup(&["--outline"]).definition_picker.unwrap();
    assert_eq!(outline.path.as_ref(), Some(&b.path));
    assert_eq!(outline.files_searched, 1);
    assert!(outline.match_count >= 2);
    let empty = lookup(&["--symbol", "Missing"]);
    assert_eq!(empty.definition_picker.unwrap().selected_number, None);
    assert_eq!(empty.selected_file.as_ref(), Some(&b.path));
    let unique = lookup(&["--symbol", "A", "--if-revision", &revision]);
    assert!(unique.definition_picker.is_none());
    check_navigation_history(root, &win, &unique);
    assert_eq!(unique.selected_file.unwrap().as_str(), "A.java");
    assert_eq!(unique.source_position.unwrap().head_line, Some(1));
}

fn check_navigation_history(root: &Path, win: &str, initial: &LiveWindowSnapshot) {
    fn revision(state: &LiveWindowSnapshot) -> String {
        state
            .state
            .review()
            .unwrap()
            .view_revision
            .value()
            .to_string()
    }
    let args = ["window", "navigate", "--window", win, "--direction"];
    let navigate = |direction: &str, state: &LiveWindowSnapshot| {
        json::<LiveWindowSnapshot>(
            root,
            &[&args[..], &[direction, "--if-revision", &revision(state)]].concat(),
        )
    };
    let rejected = |direction: &str, rev: &str| {
        assert!(
            !run(
                root,
                &[&args[..], &[direction, "--if-revision", rev]].concat()
            )
            .status
            .success()
        );
    };
    assert_eq!((initial.back_count, initial.forward_count), (2, 0));
    rejected("forward", &revision(initial));
    rejected("back", "1");
    let back = navigate("back", initial);
    assert_eq!(back.selected_file.as_ref().unwrap().as_str(), "B.java");
    assert_eq!(back.source_position.unwrap().head_line, Some(3));
    assert_eq!(back.source_position.unwrap().column, Some(8));
    assert_eq!((back.back_count, back.forward_count), (1, 1));
    let forward = navigate("forward", &back);
    assert_eq!(forward.selected_file, initial.selected_file);
    assert_eq!(forward.source_position, initial.source_position);
    let at_start = navigate("back", &navigate("back", &forward));
    assert_eq!(at_start.selected_file.as_ref().unwrap().as_str(), "A.java");
    assert_eq!((at_start.back_count, at_start.forward_count), (0, 2));
    rejected("back", &revision(&at_start));
    let branch: LiveWindowSnapshot =
        json(root, &["window", "jump", "--window", win, "--line", "2"]);
    assert_eq!((branch.back_count, branch.forward_count), (1, 0));
    rejected("forward", &revision(&branch));
    let previous = navigate("back", &branch);
    assert_eq!(previous.source_position, at_start.source_position);
    assert_eq!(
        navigate("forward", &previous).source_position,
        branch.source_position
    );
}

#[test]
fn live_checks_keep_numbers_and_jump_across_both_sides() {
    use teamy_git::domain::RenderMode;
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("old")).unwrap();
    fs::create_dir(root.join("new")).unwrap();
    fs::write(root.join("new/A.md"), "# Review\n<<<<<<< new\n").unwrap();
    fs::write(
        root.join("old/B.java"),
        "class B {\n if (n == 0) return;\n run();\n}\n",
    )
    .unwrap();
    fs::write(root.join("new/B.java"), "class B {\n run();\n}\n").unwrap();
    fs::write(root.join("new/C.java"), "throw new Error();\n").unwrap();
    let opened: ReviewOpenReport = json(
        root,
        &["review", "folders", "--base", "old", "--head", "new"],
    );
    let id = opened.session_id.as_str();
    let expected: FilesChecksReport = json(root, &["files", "checks", "--session", id]);
    assert_eq!(expected.checks.len(), 2);
    fs::write(root.join("new/A.md"), "changed on disk").unwrap();
    let (_gui, win) = launch(root, id);
    let command = ["window", "checks", "--window", &win];
    let checks = |extra: &[&str]| json::<LiveWindowSnapshot>(root, &[&command[..], extra].concat());
    let reject =
        |args: &[&str]| assert!(!run(root, &[&command[..], args].concat()).status.success());
    reject(&["--pick", "1", "--if-revision", "1"]);
    reject(&["--pick", "1"]);
    reject(&["--topic", "guard", "--focus", "validation"]);
    let all = checks(&[]);
    let picker = all.check_picker.unwrap();
    assert_eq!(all.render_mode, Some(RenderMode::RenderedMarkdown));
    assert_eq!(picker.total_count, 2);
    assert_eq!(picker.skipped_throws, 1);
    assert_eq!(picker.topics, expected.topics);
    assert_eq!(
        checks(&["--include-new-throws"])
            .check_picker
            .unwrap()
            .total_count,
        3
    );
    let guard = checks(&["--topic", "guard"]).check_picker.unwrap();
    assert_eq!(guard.selected_number, Some(2));
    assert_eq!(guard.visible_count, 1);
    assert_eq!(guard.selected.as_ref(), expected.checks.get(1));
    reject(&["--pick", "1", "--if-revision", "1"]);
    reject(&["--pick", "2", "--if-revision", "99"]);
    let selected = checks(&["--pick", "2", "--if-revision", "1"]);
    assert!(selected.check_picker.is_none());
    assert_eq!(selected.selected_file.as_ref().unwrap().as_str(), "B.java");
    assert_eq!(selected.source_position.unwrap().base_line, Some(2));
    let modified: LiveWindowSnapshot = json(
        root,
        &["window", "filter", "--window", &win, "--query", "C.java"],
    );
    assert_eq!(modified.matching_files, 1);
    assert_eq!(checks(&[]).check_picker.unwrap().total_count, 0);
    let current = checks(&["--current-file"]).check_picker.unwrap();
    assert_eq!(current.selected_number, Some(1));
    assert_eq!(current.path, selected.selected_file);
    assert!(checks(&["--dismiss"]).check_picker.is_none());
    let _: LiveWindowSnapshot = json(root, &["window", "filter", "--window", &win]);
    let _: LiveWindowSnapshot = checks(&["--topic", "conflict"]);
    let text = checks(&["--pick", "1", "--if-revision", "2"]);
    assert_eq!(text.render_mode, Some(RenderMode::PlainSource));
    assert_eq!(text.source_position.unwrap().head_line, Some(2));
    assert_eq!(text.selected_file, all.selected_file);
    let back = |revision: &str| {
        json::<LiveWindowSnapshot>(
            root,
            &[
                "window",
                "navigate",
                "--window",
                &win,
                "--direction",
                "back",
                "--if-revision",
                revision,
            ],
        )
    };
    let earlier = back("3");
    assert_eq!(earlier.source_position, selected.source_position);
    let preview = back("4");
    assert_eq!(preview.render_mode, all.render_mode);
    assert_eq!(preview.selected_file, all.selected_file);
    assert!(preview.source_position.is_none());
}

#[test]
fn find_crosses_styles_and_the_first_capture_shows_the_last_match() {
    use teamy_git::domain::RenderMode;
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("old")).unwrap();
    fs::create_dir(root.join("new")).unwrap();
    fs::write(root.join("old/Find.md"), "old_only\n").unwrap();
    let text = format!(
        "# Alpha\n\nalphabet\n\n{}| Label | Last |\n| --- | --- |\n| Content | **Final** alpha |\n",
        "A paragraph to put the last match well below the fold.\n\n".repeat(70)
    );
    fs::write(root.join("new/Find.md"), text).unwrap();
    let opened: ReviewOpenReport = json(
        root,
        &["review", "folders", "--base", "old", "--head", "new"],
    );
    let (_gui, win) = launch(root, opened.session_id.as_str());
    let command = ["window", "find", "--window", &win];
    let find = |args: &[&str]| json::<LiveWindowSnapshot>(root, &[&command[..], args].concat());
    let reject =
        |args: &[&str]| assert!(!run(root, &[&command[..], args].concat()).status.success());
    reject(&["--pick", "1"]);
    reject(&["--direction", "next"]);
    reject(&["--text", "alpha", "--direction", "next"]);
    reject(&["--whole-word"]);
    assert_eq!(find(&[]).find.unwrap().match_count, 0);
    assert_eq!(find(&["--text", "alpha"]).find.unwrap().match_count, 3);
    let first = find(&["--text", "alpha", "--whole-word"]);
    assert_eq!(first.render_mode, Some(RenderMode::RenderedMarkdown));
    assert!(first.source_position.is_none());
    let info = first.find.unwrap();
    assert_eq!(info.match_count, 2);
    assert_eq!(info.selected_number, Some(1));
    let last = find(&["--direction", "previous"]).find.unwrap();
    assert_eq!(last.selected_number, Some(2));
    assert!(last.block > info.block);
    assert_eq!(last.column, Some(7));
    assert_eq!(find(&["--direction", "next"]).find.unwrap(), info);
    assert_eq!(find(&["--pick", "2"]).find.unwrap(), last);
    reject(&["--pick", "3"]);
    assert_eq!(
        find(&["--text", "alpha", "--case-sensitive", "--whole-word"])
            .find
            .unwrap()
            .match_count,
        1
    );
    assert_eq!(
        find(&["--text", "final **alpha"]).find.unwrap().match_count,
        0
    );
    let start = find(&["--text", "Alpha", "--case-sensitive"]);
    assert_eq!(start.find.unwrap().block, info.block);
    let end = find(&["--text", "Final alpha"]);
    assert_eq!(end.find.unwrap().block, last.block);
    assert_eq!(end.state, first.state);
    capture(root, &win, "end.png");
    let png = image::open(root.join("end.png")).unwrap().into_rgb8();
    let highlighted = png
        .enumerate_pixels()
        .filter(|(_, y, p)| *y > png.height() / 2 && p.0 == SHELL_WARNING)
        .count();
    assert!(
        highlighted > 80,
        "Active match was outside the viewport ({highlighted} highlighted pixels)"
    );
    let source: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "render-mode",
            "set",
            "--window",
            &win,
            "--mode",
            "plain-source",
            "--if-revision",
            "1",
        ],
    );
    assert!(source.find.is_none());
    let old = find(&["--text", "old_only"]);
    assert_eq!(old.state, source.state);
    assert_eq!(old.source_position.unwrap().base_line, Some(1));
    assert_eq!(old.source_position.unwrap().head_line, None);
    assert_eq!(old.find.unwrap().block, None);
    assert!(find(&["--dismiss"]).find.is_none());
}

#[test]
fn search_pages_follow_filters_and_reopen_at_the_same_occurrence() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("old")).unwrap();
    fs::create_dir(root.join("new")).unwrap();
    fs::write(root.join("old/A.java"), "keep\nπ call(x);\n").unwrap();
    fs::write(root.join("new/A.java"), "keep\nπ call(y); call(z);\n").unwrap();
    fs::write(root.join("new/B.java"), "call();\n".repeat(104)).unwrap();
    let opened: ReviewOpenReport = json(
        root,
        &["review", "folders", "--base", "old", "--head", "new"],
    );
    let (_gui, win) = launch(root, opened.session_id.as_str());
    let command = ["window", "search", "--window", &win];
    let search = |args: &[&str]| json::<LiveWindowSnapshot>(root, &[&command[..], args].concat());
    let reject =
        |args: &[&str]| assert!(!run(root, &[&command[..], args].concat()).status.success());
    reject(&["--page", "next"]);
    reject(&["--pick", "1", "--if-revision", "1"]);
    reject(&["--offset", "1"]);
    reject(&["--side", "head"]);
    assert_eq!(search(&[]).search_picker.unwrap().match_count, None);
    let first = search(&["--text", "call"]).search_picker.unwrap();
    assert_eq!(first.match_count, Some(107));
    assert_eq!(first.visible_count, 100);
    assert_eq!(first.base_line, Some(2));
    assert_eq!(first.column, Some(3));
    reject(&["--page", "previous"]);
    reject(&["--pick", "0", "--if-revision", "1"]);
    reject(&["--pick", "101", "--if-revision", "1"]);
    let second = search(&["--page", "next"]).search_picker.unwrap();
    assert_eq!(second.selected_number, Some(101));
    assert_eq!(second.visible_count, 7);
    reject(&["--page", "next"]);
    assert_eq!(
        search(&["--page", "previous"]).search_picker.unwrap(),
        first
    );
    reject(&["--pick", "3", "--if-revision", "42"]);
    let third = search(&["--pick", "3", "--if-revision", "1"]);
    assert!(third.search_picker.is_none());
    assert_eq!(third.find.unwrap().selected_number, Some(3));
    assert_eq!(third.source_position.unwrap().head_line, Some(2));
    assert_eq!(third.source_position.unwrap().column, Some(12));
    assert_eq!(search(&[]).search_picker.unwrap().selected_number, Some(3));
    let prior = search(&["--pick", "1", "--if-revision", "2"]);
    assert_eq!(prior.find.unwrap().selected_number, Some(1));
    assert_eq!(prior.source_position.unwrap().base_line, Some(2));
    let _: LiveWindowSnapshot = json(
        root,
        &["window", "filter", "--window", &win, "--kind", "added"],
    );
    assert_eq!(search(&[]).search_picker.unwrap().match_count, None);
    let filtered = search(&[
        "--text",
        "call",
        "--side",
        "head",
        "--changes-only",
        "--offset",
        "100",
    ]);
    let info = filtered.search_picker.unwrap();
    assert_eq!(info.match_count, Some(104));
    assert_eq!(info.visible_count, 4);
    assert_eq!(info.selected_path.unwrap().as_str(), "B.java");
    let _: LiveWindowSnapshot = json(root, &["window", "filter", "--window", &win]);
    reject(&["--pick", "101", "--if-revision", "3"]);
    assert!(search(&["--dismiss"]).search_picker.is_none());
}

#[test]
fn launcher_narrows_folder_roots_and_never_falls_back_to_the_whole_project() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    for side in ["base", "head"] {
        for version in ["mc-1.20", "mc-1.21"] {
            let path = root.join(side).join(version);
            fs::create_dir_all(path.join("src")).unwrap();
            fs::write(path.join("src/Main.java"), side).unwrap();
            fs::write(path.join("log"), side).unwrap();
        }
    }
    let gui = empty_window(root);
    let (gui, win) = registered(root, gui);
    let launch = ["window", "launcher", "--window", &win];
    let form = |args: &[&str]| json::<LiveWindowSnapshot>(root, &[&launch[..], args].concat());
    let pairs = form(&[
        "--mode", "folders", "--base", "base", "--head", "head", "--picker", "pairs", "--query",
        "1.21 src",
    ]);
    assert_eq!(pairs.matching_folder_pairs, Some(1));
    assert_eq!(pairs.launcher_picker, Some(LauncherPicker::Pairs));
    let before = capture(root, &win, "pairs.png");
    assert!(
        !run(root, &[&launch[..], &["--pair", "mc-1.21/build"]].concat())
            .status
            .success()
    );
    assert_eq!(
        json::<LiveWindowSnapshot>(root, &["window", "show", "--window", &win])
            .matching_folder_pairs,
        Some(1)
    );
    let selected = form(&["--pair", "mc-1.21/src"]);
    assert_eq!(selected.folder_pair.as_deref(), Some("mc-1.21/src"));
    assert_eq!(selected.matching_folder_pairs, None);
    assert_ne!(capture(root, &win, "chosen.png").sha256, before.sha256);
    assert!(form(&["--clear-pair"]).folder_pair.is_none());
    assert!(
        !run(
            root,
            &[&launch[..], &["--pair", "mc-1.21", "--clear-pair"]].concat()
        )
        .status
        .success()
    );
    form(&["--pair", "mc-1.21/src"]);
    fs::rename(
        root.join("head/mc-1.21/src"),
        root.join("head/mc-1.21/gone"),
    )
    .unwrap();
    let submit = ["window", "submit", "--window", &win];
    let failed = run(root, &submit);
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("No matching folder pair"));
    assert_eq!(
        json::<SessionListReport>(root, &["session", "list"]).sessions,
        []
    );
    form(&["--pair", "mc-1.20/src"]);
    let ready: LiveWindowSnapshot = json(root, &submit);
    assert_eq!(ready.selected_file.unwrap().as_str(), "Main.java");
    assert_eq!(ready.matching_files, 1);
    assert!(ready.folder_pair.is_none());
    close_window(gui, root, &win);
}
