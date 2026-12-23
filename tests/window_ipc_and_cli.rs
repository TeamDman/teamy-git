use eframe::egui::Context;
use facet::Facet;
use image::ExtendedColorType;
use image::ImageEncoder;
use image::codecs::png::PngEncoder;
use sha2::Digest;
use sha2::Sha256;
use std::fs;
use std::process::Output;
use std::process::{self};
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use teamy_git::domain::ExplorerAction;
use teamy_git::domain::LauncherMode;
use teamy_git::domain::RenderMode;
use teamy_git::domain::Revision;
use teamy_git::domain::SessionId;
use teamy_git::domain::StateProvenance;
use teamy_git::domain::ViewId;
use teamy_git::domain::WindowId;
use teamy_git::paths::AppHome;
use teamy_git::window_ipc::LiveWindowCapturePayload;
use teamy_git::window_ipc::LiveWindowSnapshot;
use teamy_git::window_ipc::MAX_WINDOW_IPC_FRAME_BYTES;
use teamy_git::window_ipc::ReviewAction;
use teamy_git::window_ipc::ReviewIdentity;
use teamy_git::window_ipc::WindowCaptureReport;
use teamy_git::window_ipc::WindowDisplay;
use teamy_git::window_ipc::WindowIpcClient;
use teamy_git::window_ipc::WindowIpcCodec;
use teamy_git::window_ipc::WindowIpcServer;
use teamy_git::window_ipc::WindowIpcServerHandle;
use teamy_git::window_ipc::WindowListReport;
use teamy_git::window_ipc::WindowRendezvous;
use teamy_git::window_ipc::WindowRpcEnvelope;
use teamy_git::window_ipc::WindowRpcErrorKind as Kind;
use teamy_git::window_ipc::WindowRpcRequest as Request;
use teamy_git::window_ipc::WindowRpcResponse as Response;
use teamy_git::window_ipc::WindowState;
use tempfile::TempDir;
#[cfg(unix)]
use tokio::net::UnixStream;
#[cfg(windows)]
use tokio::net::windows::named_pipe::ClientOptions;
use tokio::process::Command;
use tokio::sync::mpsc;

fn home(dir: &TempDir) -> AppHome {
    AppHome(dir.path().to_owned())
}

#[test]
fn launcher_snapshot_has_no_review_identity() {
    let id = WindowId::generate().unwrap();
    let state = LiveWindowSnapshot {
        provenance: StateProvenance::Live {
            window_id: id.to_string(),
        },
        window_id: id,
        display: WindowDisplay::Native,
        pid: process::id(),
        state: WindowState::Launcher {
            saved_session_count: 0,
        },
        explorer_layout: None,
        explorer_sort: None,
        explorer_hover_preview: false,
        explorer_anchor: None,
        explorer_focus: None,
        expanded_dirs: Vec::new(),
        visible_tree_rows: None,
        explorer_visible: false,
        file_filter: None,
        matching_files: 0,
        content_counts: None,
        jar_counts: None,
        jar: None,
        class_selection: None,
        java_source: None,
        method_picker: None,
        drafts_visible: false,
        pending_operation: None,
        launcher_mode: Some(LauncherMode::Commits),
        launcher_picker: None,
        commit_form: None,
        revision_picker: None,
        choices: None,
        path_form: None,
        workspace_root_count: 0,
        matching_pull_requests: None,
        matching_folder_pairs: None,
        matching_jars: None,
        folder_pair: None,
        folder_base_commit: None,
        folder_base_prefix: None,
        folder_tag_prefix: None,
        folder_prefix: None,
        folder_tag_pins: vec![],
        folder_batch: vec![],
        batch_progress: None,
        matching_repositories: None,
        selected_file: None,
        open_tabs: vec![],
        preview_tab: None,
        render_mode: None,
        source_position: None,
        diff: None,
        displayed_source_rows: None,
        hidden_context_lines: None,
        find: None,
        viewport_width_px: 1180,
        viewport_height_px: 760,
        pixels_per_point: 1.0,
        dirty_draft_editor: false,
        progress: None,
        definition_picker: None,
        sfm_definition: None,
        check_picker: None,
        compare_picker: None,
        search_picker: None,
        markdown: None,
        preview: None,
        export: None,
        split_ratios: None,
        browser: None,
        command_palette: None,
        back_count: 0,
        forward_count: 0,
        editor: None,
    };
    let snapshot = Response::Snapshot(state);
    let frame = facet_json::to_string(&snapshot).unwrap();
    assert!(
        !frame.contains("session_id") && !frame.contains("view_id"),
        "{frame}"
    );
    assert_eq!(
        facet_json::from_str::<Response>(&frame).unwrap_or_else(|e| panic!("{frame}: {e:?}")),
        snapshot
    );
}
async fn run(dir: &TempDir, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_teamy-git"))
        .current_dir(dir.path())
        .env("TEAMY_GIT_HOME", dir.path())
        .args(["--output-format", "json", "window"])
        .args(args)
        .output()
        .await
        .unwrap()
}
async fn ok<T: Facet<'static>>(dir: &TempDir, args: &[&str]) -> T {
    let out = run(dir, args).await;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    facet_json::from_slice(&out.stdout).unwrap()
}
async fn fails(dir: &TempDir, args: &[&str], message: &str) {
    let out = run(dir, args).await;
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains(message), "{stderr}");
}

fn png() -> Vec<u8> {
    let mut bytes = Vec::new();
    PngEncoder::new(&mut bytes)
        .write_image(
            &[12, 24, 56, 255, 1, 2, 3, 255],
            2,
            1,
            ExtendedColorType::Rgba8,
        )
        .unwrap();
    bytes
}

#[expect(
    clippy::too_many_lines,
    reason = "Test IPC fixture constructs a complete LiveWindowSnapshot and handler loop"
)]
fn host(dir: &TempDir) -> (WindowIpcServerHandle, Arc<AtomicUsize>) {
    let (tx, mut rx) = mpsc::channel(16);
    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&wakes);
    let wake = WindowIpcServer::egui_waker(Context::default());
    let session_id = SessionId::parse("session").unwrap();
    let view_id = ViewId::default_view();
    let handle = WindowIpcServer::start(
        home(dir),
        tx,
        Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
            wake();
        }),
    )
    .unwrap();
    let window_id = handle.window_id().clone();
    let mut state = LiveWindowSnapshot {
        provenance: StateProvenance::Live {
            window_id: window_id.to_string(),
        },
        window_id,
        display: WindowDisplay::Native,
        pid: process::id(),
        state: WindowState::Review(ReviewIdentity {
            session_id,
            view_id,
            session_revision: Revision::new(7).unwrap(),
            view_revision: Revision::INITIAL,
        }),
        explorer_layout: None,
        explorer_sort: None,
        explorer_hover_preview: false,
        explorer_anchor: None,
        explorer_focus: None,
        expanded_dirs: Vec::new(),
        visible_tree_rows: None,
        explorer_visible: true,
        file_filter: None,
        matching_files: 0,
        content_counts: None,
        jar_counts: None,
        jar: None,
        class_selection: None,
        java_source: None,
        method_picker: None,
        drafts_visible: false,
        pending_operation: None,
        launcher_mode: None,
        launcher_picker: None,
        commit_form: None,
        revision_picker: None,
        choices: None,
        path_form: None,
        workspace_root_count: 0,
        matching_pull_requests: None,
        matching_folder_pairs: None,
        matching_jars: None,
        folder_pair: None,
        folder_base_commit: None,
        folder_base_prefix: None,
        folder_tag_prefix: None,
        folder_prefix: None,
        folder_tag_pins: vec![],
        folder_batch: vec![],
        batch_progress: None,
        matching_repositories: None,
        selected_file: None,
        open_tabs: vec![],
        preview_tab: None,
        render_mode: Some(RenderMode::default()),
        source_position: None,
        diff: None,
        displayed_source_rows: None,
        hidden_context_lines: None,
        find: None,
        viewport_width_px: 2,
        viewport_height_px: 1,
        pixels_per_point: 1.5,
        dirty_draft_editor: false,
        progress: None,
        definition_picker: None,
        sfm_definition: None,
        check_picker: None,
        compare_picker: None,
        search_picker: None,
        markdown: None,
        preview: None,
        export: None,
        split_ratios: None,
        browser: None,
        command_palette: None,
        back_count: 0,
        forward_count: 0,
        editor: None,
    };
    tokio::spawn(async move {
        while let Some(incoming) = rx.recv().await {
            let response = respond(&mut state, incoming.request);
            let _ = incoming.reply.send(response);
        }
    });
    (handle, wakes)
}
fn respond(state: &mut LiveWindowSnapshot, request: Request) -> Response {
    let request = match request {
        Request::Show => return Response::Snapshot(state.clone()),
        Request::Capture | Request::CaptureWithoutTooltips => {
            return Response::Capture(LiveWindowCapturePayload {
                snapshot: state.clone(),
                png_bytes: png(),
            });
        }
        Request::Review(action) => action,
        _ => panic!("unexpected window command"),
    };
    respond_to_review(state, request)
}

fn respond_to_review(state: &mut LiveWindowSnapshot, request: ReviewAction) -> Response {
    let WindowState::Review(identity) = &mut state.state else {
        panic!("fixture needs a review")
    };
    let Some(expected) = expected_view_revision(&request) else {
        if let ReviewAction::Filter(filter) = request {
            state.file_filter = Some(filter);
        }
        return Response::Snapshot(state.clone());
    };
    if expected != identity.view_revision {
        return Response::Error {
            kind: Kind::RevisionConflict,
            message: "Check view_revision.".into(),
            expected_revision: Some(expected.value()),
            actual_revision: Some(identity.view_revision.value()),
        };
    }
    match request {
        ReviewAction::SetLayout { .. }
        | ReviewAction::SetDiff { .. }
        | ReviewAction::Tab { .. }
        | ReviewAction::Step { .. }
        | ReviewAction::Navigate { .. } => {}
        ReviewAction::Class { selection, .. } => {
            state.class_selection = Some(selection);
            return Response::Snapshot(state.clone());
        }
        ReviewAction::SelectFile { path, .. } => state.selected_file = Some(path),
        ReviewAction::Filter(_)
        | ReviewAction::FocusExplorer { .. }
        | ReviewAction::Mark { .. }
        | ReviewAction::Editor(_)
        | ReviewAction::Find(_)
        | ReviewAction::ExpandDiff { .. }
        | ReviewAction::RevealSource { .. }
        | ReviewAction::Jump(_) => unreachable!(),
        ReviewAction::Explorer { action, .. } => match action {
            ExplorerAction::Visibility(visible) => {
                state.explorer_visible = visible;
            }
            ExplorerAction::Layout(layout) => {
                state.explorer_layout = Some(layout);
            }
            _ => unreachable!("Folder actions use a live reader"),
        },
        ReviewAction::SetExplorerVisible { visible, .. } => state.explorer_visible = visible,
        ReviewAction::SetDraftsVisible { visible, .. } => state.drafts_visible = visible,
        ReviewAction::SetRenderMode { render_mode, .. } => state.render_mode = Some(render_mode),
    }
    identity.view_revision = expected.next().unwrap();
    Response::Snapshot(state.clone())
}
async fn missing(dir: &TempDir, id: &str) {
    fails(dir, &["show", "--window", id], "not found or stale").await;
    fails(
        dir,
        &["capture", "--window", id, "--out", "shot.png"],
        "not found or stale",
    )
    .await;
    assert!(!dir.path().join("shot.png").exists());
}
#[tokio::test]
async fn empty_and_missing() {
    let dir = TempDir::new().unwrap();
    assert_eq!(ok::<WindowListReport>(&dir, &["list"]).await.windows, []);
    missing(&dir, "win-missing").await;
    fails(
        &dir,
        &[
            "select-file",
            "--window",
            "win-missing",
            "--path",
            "a",
            "--if-revision",
            "1",
        ],
        "not found or stale",
    )
    .await;
    assert!(!WindowIpcClient::new(home(&dir)).windows_dir().exists());
}

#[tokio::test]
async fn independent_windows() {
    let dir = TempDir::new().unwrap();
    let (a, _) = host(&dir);
    let (b, _) = host(&dir);
    let id = a.window_id().as_str();
    assert_ne!(a.window_id(), b.window_id());
    let list: WindowListReport = ok(&dir, &["list"]).await;
    assert_eq!(list.windows.len(), 2);
    assert!(list.windows[0].window_id < list.windows[1].window_id);
    for h in [&a, &b] {
        assert!(
            list.windows
                .iter()
                .any(|w| w.window_id == *h.window_id() && w.pid == process::id())
        );
    }
    let selected: LiveWindowSnapshot = ok(
        &dir,
        &[
            "select-file",
            "--window",
            id,
            "--path",
            "a.rs",
            "--if-revision",
            "1",
        ],
    )
    .await;
    assert_eq!(selected.selected_file.unwrap().as_str(), "a.rs");
    let hide = [
        "explorer",
        "set",
        "--window",
        id,
        "--visibility",
        "hide",
        "--if-revision",
        "2",
    ];
    assert!(!ok::<LiveWindowSnapshot>(&dir, &hide).await.explorer_visible);
    fails(
        &dir,
        &hide,
        "revision conflict: expected 2, actual 3. Check view_revision.",
    )
    .await;
    let changed: LiveWindowSnapshot = ok(
        &dir,
        &[
            "render-mode",
            "set",
            "--window",
            id,
            "--mode",
            "plain-source",
            "--if-revision",
            "3",
        ],
    )
    .await;
    assert_eq!(changed.render_mode, Some(RenderMode::PlainSource));
    assert_eq!(changed.state.review().unwrap().view_revision.value(), 4);
    let other: LiveWindowSnapshot = ok(&dir, &["show", "--window", b.window_id().as_str()]).await;
    assert_eq!(
        other.state.review().unwrap().view_revision,
        Revision::INITIAL
    );
    assert!(other.explorer_visible && other.selected_file.is_none());
    assert_eq!(other.render_mode, Some(RenderMode::default()));
}
fn marker(handle: &WindowIpcServerHandle) -> WindowRendezvous {
    facet_json::from_slice(&fs::read(handle.marker_path()).unwrap()).unwrap()
}
#[tokio::test]
async fn authentication_and_capacity() {
    let dir = TempDir::new().unwrap();
    let (handle, wakes) = host(&dir);
    let m = marker(&handle);
    let valid = WindowRpcEnvelope {
        protocol_version: m.protocol_version,
        window_id: m.window_id.clone(),
        auth_token: m.auth_token.clone(),
        request: Request::Show,
    };
    for debug in [format!("{m:?}"), format!("{valid:?}")] {
        assert!(debug.contains("<redacted>") && !debug.contains(&m.auth_token));
    }
    for kind in [
        Kind::Unauthorized,
        Kind::ProtocolMismatch,
        Kind::WindowMismatch,
    ] {
        let mut bad = valid.clone();
        match kind {
            Kind::Unauthorized => bad.auth_token = "x".repeat(64),
            Kind::ProtocolMismatch => bad.protocol_version += 1,
            Kind::WindowMismatch => bad.window_id = WindowId::generate().unwrap(),
            _ => unreachable!(),
        }
        #[cfg(windows)]
        let mut stream = ClientOptions::new().open(handle.pipe_name()).unwrap();
        #[cfg(unix)]
        let mut stream = UnixStream::connect(handle.pipe_name()).await.unwrap();
        WindowIpcCodec::write_frame(&mut stream, &bad)
            .await
            .unwrap();
        let response: Response = WindowIpcCodec::read_frame(&mut stream).await.unwrap();
        assert!(matches!(response,Response::Error{kind:k,..} if k==kind));
    }
    assert_eq!(wakes.load(Ordering::SeqCst), 0);
    let client = WindowIpcClient::new(home(&dir));
    for _ in 0..20 {
        client.show_window(handle.window_id()).await.unwrap();
    }
    assert_eq!(wakes.load(Ordering::SeqCst), 20);
}
#[tokio::test]
async fn invalid_lengths() {
    for n in [
        0,
        u32::try_from(MAX_WINDOW_IPC_FRAME_BYTES + 1).unwrap(),
        u32::MAX,
    ] {
        let bytes = n.to_le_bytes();
        let error = WindowIpcCodec::read_frame::<_, Request>(&mut bytes.as_slice())
            .await
            .unwrap_err();
        assert!(error.to_string().contains("invalid frame length"));
    }
}
#[tokio::test]
async fn capture_once() {
    let dir = TempDir::new().unwrap();
    let (h, wakes) = host(&dir);
    let id = h.window_id().as_str();
    let args = ["capture", "--window", id, "--out", "shots/shot.png"];
    let report: WindowCaptureReport = ok(&dir, &args).await;
    let bytes = png();
    let path = dir.path().join("shots/shot.png");
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(
        report,
        WindowCaptureReport {
            display: WindowDisplay::Native,
            window_id: h.window_id().clone(),
            state: WindowState::Review(ReviewIdentity {
                session_id: SessionId::parse("session").unwrap(),
                view_id: ViewId::default_view(),
                session_revision: Revision::new(7).unwrap(),
                view_revision: Revision::INITIAL,
            }),
            provenance: StateProvenance::Live {
                window_id: id.into()
            },
            width_px: 2,
            height_px: 1,
            pixels_per_point: 1.5,
            output_path: "shots/shot.png".into(),
            sha256: format!("{:x}", Sha256::digest(&bytes)),
            byte_len: bytes.len()
        }
    );
    fails(&dir, &args, "already exists").await;
    assert_eq!(fs::read(path).unwrap(), bytes);
    let bare: WindowCaptureReport =
        ok(&dir, &["capture", "--window", id, "--out", "bare-shot.png"]).await;
    assert_eq!(bare.output_path, "bare-shot.png");
    assert_eq!(fs::read(dir.path().join("bare-shot.png")).unwrap(), bytes);
    assert_eq!(wakes.load(Ordering::SeqCst), 2);
}
#[tokio::test]
async fn shutdown_and_stale_marker() {
    let dir = TempDir::new().unwrap();
    let (h, _) = host(&dir);
    let path = h.marker_path().to_owned();
    let mut m = marker(&h);
    h.shutdown();
    assert!(!path.exists());
    missing(&dir, m.window_id.as_str()).await;
    m.pid = u32::MAX;
    fs::write(&path, facet_json::to_vec(&m).unwrap()).unwrap();
    assert_eq!(ok::<WindowListReport>(&dir, &["list"]).await.windows, []);
    #[cfg(windows)]
    assert!(!path.exists());
}

fn expected_view_revision(request: &ReviewAction) -> Option<Revision> {
    match request {
        ReviewAction::Mark { .. }
        | ReviewAction::Editor(_)
        | ReviewAction::Find(_)
        | ReviewAction::ExpandDiff { .. }
        | ReviewAction::RevealSource { .. }
        | ReviewAction::Jump(_)
        | ReviewAction::Filter(_) => None,
        ReviewAction::Tab {
            expected_view_revision,
            ..
        }
        | ReviewAction::Navigate {
            expected_view_revision,
            ..
        }
        | ReviewAction::Step {
            expected_view_revision,
            ..
        }
        | ReviewAction::SelectFile {
            expected_view_revision,
            ..
        }
        | ReviewAction::SetLayout {
            expected_view_revision,
            ..
        }
        | ReviewAction::Class {
            expected_view_revision,
            ..
        }
        | ReviewAction::SetDiff {
            expected_view_revision,
            ..
        }
        | ReviewAction::FocusExplorer {
            expected_view_revision,
            ..
        }
        | ReviewAction::Explorer {
            expected_view_revision,
            ..
        }
        | ReviewAction::SetExplorerVisible {
            expected_view_revision,
            ..
        }
        | ReviewAction::SetDraftsVisible {
            expected_view_revision,
            ..
        }
        | ReviewAction::SetRenderMode {
            expected_view_revision,
            ..
        } => Some(*expected_view_revision),
    }
}
