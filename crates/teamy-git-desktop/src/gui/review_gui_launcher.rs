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
use eframe::egui::Context;
#[cfg(windows)]
use eframe::egui::IconData;
use eframe::egui::Vec2;
use eframe::egui::ViewportBuilder;
use tokio::sync::mpsc;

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
        let create = move |ctx: Context| -> Result<ReviewGuiApp, WindowIpcError> {
            let (tx, ipc_rx) = mpsc::channel(32);
            theme::configure(&ctx);
            let server =
                WindowIpcServer::start(app_home, tx, WindowIpcServer::egui_waker(ctx.clone()))?;
            Ok(ReviewGuiApp::new(
                store, launcher, active, notice, server, ipc_rx, ctx,
            ))
        };
        let size = Vec2::new(1180., 760.);
        if let Some(options) = headless {
            let ctx = Context::default();
            let app = create(ctx.clone())?;
            return HeadlessWindow::run(&ctx, app, size, options.pixels_per_point());
        }
        let viewport = ViewportBuilder::default()
            .with_inner_size(size)
            .with_min_inner_size(PendingResize::MIN_SIZE);
        #[cfg(windows)]
        let viewport = viewport.with_icon(IconData::default());
        let options = eframe::NativeOptions {
            viewport,
            ..Default::default()
        };
        eframe::run_native(
            "Teamy Git · Read-only review",
            options,
            Box::new(move |cc| {
                if let Err(error) = EmbeddedWindowIcon::apply(cc) {
                    tracing::warn!(%error, "could not apply embedded window icon");
                }
                Ok(Box::new(create(cc.egui_ctx.clone())?))
            }),
        )
        .map_err(|e| eyre::eyre!("Could not run review window: {e}"))
    }
}
