use super::AttachedReviewSession;
use super::EmbeddedWindowIcon;
use super::ReviewGuiApp;
use super::SessionLauncherState;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::paths::AppHome;
use crate::store::SessionStore;
use eframe::egui::Context;
#[cfg(windows)]
use eframe::egui::IconData;
use eframe::egui::ViewportBuilder;
use std::sync::Arc;
use std::sync::OnceLock;
use tokio::runtime::Handle;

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
        if session_id.is_none() && view_id.is_some() {
            eyre::bail!("--view requires --session");
        }
        let runtime = Handle::current();
        let store = SessionStore::new(app_home.clone());
        let context = Arc::new(OnceLock::<Context>::new());
        let attach = |session, view| {
            AttachedReviewSession::open(
                &runtime,
                app_home.clone(),
                store.clone(),
                session,
                view,
                Arc::clone(&context),
            )
        };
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
        let app = ReviewGuiApp {
            runtime,
            app_home,
            store,
            context,
            launcher,
            show_launcher: active.is_none(),
            active,
            notice,
        };
        let viewport = ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([760.0, 460.0]);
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
                Ok(Box::new(app))
            }),
        )
        .map_err(|e| eyre::eyre!("Could not run review window: {e}"))
    }
}
