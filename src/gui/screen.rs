use super::LauncherScreen;
use super::ReviewWindowState;
use crate::domain::Revision;
use crate::operations::FilesDefinitionsReport;

#[derive(Debug)]
pub(super) enum Screen {
    Launcher(Box<LauncherScreen>),
    Review(Box<ReviewWindowState>),
    Definitions(Box<FilesDefinitionsReport>, Option<Revision>),
}
