use super::LauncherScreen;
use super::ReviewWindowState;

#[derive(Debug)]
pub(super) enum Screen {
    Launcher(Box<LauncherScreen>),
    Review(Box<ReviewWindowState>),
}
