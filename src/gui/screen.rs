use super::CheckPicker;
use super::LauncherScreen;
use super::ReviewWindowState;
use super::SearchPicker;
use crate::domain::Revision;
use crate::operations::FilesDefinitionsReport;

#[derive(Debug)]
pub(super) enum Screen {
    Launcher(Box<LauncherScreen>),
    Review(Box<ReviewWindowState>),
    Checks(Box<CheckPicker>),
    Search(Box<SearchPicker>),
    Definitions(Box<FilesDefinitionsReport>, Option<Revision>),
}
