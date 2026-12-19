use super::CheckPicker;
use super::ComparePicker;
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
    Compare(Box<ComparePicker>),
    Definitions(Box<FilesDefinitionsReport>, Option<Revision>),
}
