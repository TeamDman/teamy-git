use super::EmbeddedWindowIcon;
use super::PendingResize;
use super::ReviewGuiApp;
use super::ReviewWindowState;
use super::SessionLauncherState;
use super::headless_window::HeadlessWindow;
use super::theme;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::paths::AppHome;
use crate::store::SessionStore;
use crate::window_ipc::HeadlessOptions;
use crate::window_ipc::WindowIpcError;
use crate::window_ipc::WindowIpcServer;
use cloud_terrastodon_ui_shell::sidebar_state::SidebarState;
use cloud_terrastodon_ui_shell::win32_window::clear_eframe_persisted_window_geometry;
#[cfg(windows)]
use cloud_terrastodon_ui_shell::windows_focus_sync::WindowsFocusSync;
use eframe::CreationContext;
use eframe::egui::Context;
#[cfg(windows)]
use eframe::egui::IconData;
use eframe::egui::Vec2;
use eframe::egui::ViewportBuilder;
use tokio::sync::mpsc;
#[cfg(all(windows, target_env = "msvc"))]
use windows::Win32::Foundation::HMODULE;
#[cfg(all(windows, target_env = "msvc"))]
use windows::core::Owned;

#[derive(Debug)]
pub struct ReviewGuiLauncher;
impl ReviewGuiLauncher {
    /// Run on the main thread inside the CLI's Tokio runtime.
    /// # Errors
    /// Returns validation, IPC, Git and native window failures.
    /// # Panics
    /// Panics outside a Tokio runtime.
    pub fn run(
        app_home: AppHome,
        session_id: Option<SessionId>,
        view_id: Option<ViewId>,
    ) -> eyre::Result<()> {
        Self::run_with_display(app_home, session_id, view_id, None)
    }

    /// Share the complete UI and IPC lifecycle between native and CPU-only windows.
    /// # Errors
    /// Returns session, IPC or display failures.
    pub fn run_with_display(
        app_home: AppHome,
        session_id: Option<SessionId>,
        view_id: Option<ViewId>,
        headless: Option<HeadlessOptions>,
    ) -> eyre::Result<()> {
        if session_id.is_none() && view_id.is_some() {
            eyre::bail!("--view requires --session");
        }
        let store = SessionStore::new(app_home.clone());
        let attach = |session, view| ReviewWindowState::load(store.clone(), session, view);
        let explicit_session = session_id.is_some();
        let mut active = session_id
            .map(|id| attach(id, view_id.unwrap_or_else(ViewId::default_view)))
            .transpose()?;
        let launcher = SessionLauncherState::load(&store);
        let mut notice = None;
        if active.is_none()
            && let Some(latest) = launcher.sessions.first()
        {
            let id = &latest.session_id;
            match SessionLauncherState::resolve_default_view(&store, id)
                .and_then(|view| attach(id.clone(), view))
            {
                Ok(attached) => active = Some(attached),
                Err(error) => {
                    notice = Some(format!("Could not reopen saved session {id}: {error}"));
                }
            }
        }
        let persistence_path = app_home.0.join("egui_shell_state.ron");
        let create = move |ctx: Context| -> Result<ReviewGuiApp, WindowIpcError> {
            let (tx, ipc_rx) = mpsc::channel(32);
            theme::configure(&ctx);
            let server =
                WindowIpcServer::start(app_home, tx, WindowIpcServer::egui_waker(ctx.clone()))?;
            let mut app = ReviewGuiApp::new(store, launcher, active, notice, server, ipc_rx, ctx);
            if explicit_session {
                app.open_attached_reader();
                // Leave room for Explorer and the diff in a new Reader window.
                // Switching sessions inside an existing window preserves its rails.
                let pane = app.tabs.active_pane();
                let icons = SidebarState::icons_only();
                app.tabs.set_pane_tabs_rail(pane, icons);
                app.tabs.set_pane_resource_navigation(pane, icons);
            }
            Ok(app)
        };
        let size = Vec2::new(1180., 760.);
        if let Some(options) = headless {
            let ctx = Context::default();
            let app = create(ctx.clone())?;
            return HeadlessWindow::run(&ctx, app, size, options.pixels_per_point());
        }
        #[cfg(all(windows, target_env = "msvc"))]
        let _opengl = load_native_renderer()?;
        let viewport = ViewportBuilder::default()
            .with_inner_size(size)
            .with_min_inner_size(PendingResize::MIN_SIZE);
        #[cfg(windows)]
        let viewport = viewport.with_icon(IconData::default());
        let options = eframe::NativeOptions {
            viewport,
            persist_window: false,
            persistence_path: Some(persistence_path),
            window_builder: Some(Box::new(move |builder| {
                clear_eframe_persisted_window_geometry(builder, [size.x, size.y])
            })),
            ..Default::default()
        };
        eframe::run_native(
            "Teamy Git · Read-only review",
            options,
            Box::new(move |cc| {
                if let Err(error) = EmbeddedWindowIcon::apply(cc) {
                    tracing::warn!(%error, "could not apply embedded window icon");
                }
                let mut app = create(cc.egui_ctx.clone())?;
                app.window_placement.initialize(cc);
                attach_windows_focus_sync(&mut app, cc);
                Ok(Box::new(app))
            }),
        )
        .map_err(|e| eyre::eyre!("Could not run review window: {e}"))
    }
}

#[cfg(windows)]
fn attach_windows_focus_sync(app: &mut ReviewGuiApp, cc: &CreationContext<'_>) {
    app.windows_focus_sync = WindowsFocusSync::from_creation_context(cc);
}

#[cfg(not(windows))]
fn attach_windows_focus_sync(_app: &mut ReviewGuiApp, _cc: &CreationContext<'_>) {}

/// Keep a reference to the system module while glutin and the MSVC delay
/// loader resolve their imports. Neither needs to search the working directory.
#[cfg(all(windows, target_env = "msvc"))]
fn load_native_renderer() -> eyre::Result<Owned<HMODULE>> {
    use eyre::WrapErr;
    use windows::Win32::System::LibraryLoader::LOAD_LIBRARY_SEARCH_SYSTEM32;
    use windows::Win32::System::LibraryLoader::LoadLibraryExW;
    use windows::core::w;

    // SAFETY: The DLL name is a fixed NUL-terminated string, restricted to
    // System32. LoadLibraryExW returns one owned reference for FreeLibrary.
    let module = unsafe { LoadLibraryExW(w!("opengl32.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
        .wrap_err("Cannot load Windows OpenGL for the native viewer")?;
    // SAFETY: This is the only owner of the reference acquired above.
    Ok(unsafe { Owned::new(module) })
}

#[cfg(all(test, windows, target_env = "msvc"))]
#[test]
fn native_renderer_resolves_wgl_without_a_window() {
    use windows::Win32::System::LibraryLoader::GetProcAddress;
    use windows::core::s;

    let module = load_native_renderer().unwrap();
    // SAFETY: The module stays loaded and the static symbol is NUL-terminated.
    let create = unsafe { GetProcAddress(*module, s!("wglCreateContext")) };
    assert!(create.is_some());
}
