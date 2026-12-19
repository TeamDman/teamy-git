#![cfg(windows)]

use facet::Facet;
use std::fs::File;
use std::fs::{self};
use std::io::Read;
use std::io::Seek;
use std::io::SeekFrom;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Child;
use std::process::Command;
use std::thread;
use std::time::Duration;
use std::time::Instant;
use teamy_git::gui::SessionLauncherState;
use teamy_git::operations::ReviewOpenReport;
use teamy_git::operations::SessionListReport;
use teamy_git::paths::AppHome;
use teamy_git::store::SessionStore;
use teamy_git::window_ipc::LiveWindowSnapshot;
use teamy_git::window_ipc::WindowListReport;
use teamy_git_fixtures::commit;
use teamy_git_fixtures::init;
use teamy_git_fixtures::snapshot;
use tempfile::TempDir;

const EXE: &str = env!("CARGO_BIN_EXE_teamy-git");
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

#[test]
fn windows_executable_uses_console_subsystem() {
    let mut file = File::open(EXE).unwrap();
    let mut word = [0; 4];
    file.seek(SeekFrom::Start(0x3c)).unwrap();
    file.read_exact(&mut word).unwrap();
    let pe = u64::from(u32::from_le_bytes(word));
    file.seek(SeekFrom::Start(pe)).unwrap();
    file.read_exact(&mut word).unwrap();
    assert_eq!(&word, b"PE\0\0");
    // The subsystem is 68 bytes into the optional header in both PE32 and PE32+.
    file.seek(SeekFrom::Start(pe + 4 + 20 + 68)).unwrap();
    let mut subsystem = [0; 2];
    file.read_exact(&mut subsystem).unwrap();
    assert_eq!(
        u16::from_le_bytes(subsystem),
        3,
        "expected IMAGE_SUBSYSTEM_WINDOWS_CUI"
    );
}

fn command(root: &Path) -> Command {
    let mut cmd = Command::new(EXE);
    cmd.current_dir(root)
        .env("TEAMY_GIT_HOME", root.join("home"))
        .env("TEAMY_GIT_CACHE", root.join("cache"))
        .env_remove("RUST_LOG");
    cmd
}
fn stdout(root: &Path, args: &[&str]) -> String {
    let output = command(root).args(args).output().unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
fn json<T: Facet<'static>>(root: &Path, args: &[&str]) -> T {
    let content = stdout(root, &[&["--output-format", "json"][..], args].concat());
    facet_json::from_str(&content).unwrap()
}

#[test]
fn explicit_cli_commands_preserve_stdout_and_exit_codes() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    assert!(stdout(root, &["--version"]).contains(env!("CARGO_PKG_VERSION")));
    assert!(stdout(root, &["--help"]).contains("gui"));
    assert_eq!(
        json::<SessionListReport>(root, &["session", "list"]).sessions,
        []
    );
    for args in [
        vec!["gui", "--view", "second"],
        vec!["review", "gui", "--view", "second"],
    ] {
        let out = command(root).args(args).output().unwrap();
        assert!(!out.status.success());
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(error.contains("--view requires --session"), "{error}");
    }
}

struct Desktop(Child);
impl Desktop {
    fn launch(root: &Path) -> Self {
        Self(
            command(root)
                .creation_flags(CREATE_NEW_CONSOLE)
                .spawn()
                .unwrap(),
        )
    }
    fn assert_running(&mut self) {
        assert_eq!(
            self.0.try_wait().unwrap(),
            None,
            "GUI exited during startup"
        );
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "opens a standalone console and visible native window"]
fn no_args_with_standalone_console_reopens_latest_saved_session() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    fs::write(repo.join("file.md"), "Before\n").unwrap();
    let base = commit(&repo);
    fs::write(repo.join("file.md"), "After\n").unwrap();
    let head = commit(&repo);
    let before = snapshot(&repo);
    let store = SessionStore::new(AppHome(root.join("home")));
    let mut form = SessionLauncherState {
        repo_path: repo.display().to_string(),
        base: base.clone(),
        head: head.clone(),
        session_id: " earlier ".into(),
        pr_number: " 42 ".into(),
        ..SessionLauncherState::default()
    };
    let (id, view) = form.submit_open_review(&store).unwrap();
    assert_eq!(id.as_str(), "earlier");
    assert_eq!(view.as_str(), "default");
    assert_eq!(form.sessions[0].source.pr_number, Some(42));
    let id = "latest";
    let opened: ReviewOpenReport = json(
        root,
        &[
            "review",
            "open",
            "--repo",
            "repo",
            "--base",
            &base,
            "--head",
            &head,
            "--session",
            id,
        ],
    );
    assert_eq!(opened.session_id.as_str(), id);
    let mut gui = Desktop::launch(root);
    let start = Instant::now();
    loop {
        gui.assert_running();
        let list: WindowListReport = json(root, &["window", "list"]);
        if let Some(entry) = list.windows.first() {
            assert_eq!(entry.pid, gui.0.id());
            let live: LiveWindowSnapshot = json(
                root,
                &["window", "show", "--window", entry.window_id.as_str()],
            );
            assert_eq!(live.state.review().unwrap().session_id.as_str(), "latest");
            assert_eq!(live.state.review().unwrap().view_id.as_str(), "default");
            gui.assert_running();
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "GUI did not register"
        );
        thread::sleep(Duration::from_millis(100));
    }
    assert!(
        snapshot(&repo) == before,
        "review changed the source repository"
    );
}

#[test]
#[ignore = "opens a standalone console and visible native window"]
fn no_args_with_empty_home_stays_open_in_session_launcher() {
    let tmp = TempDir::new().unwrap();
    let mut gui = Desktop::launch(tmp.path());
    thread::sleep(Duration::from_millis(1500));
    gui.assert_running();
}
