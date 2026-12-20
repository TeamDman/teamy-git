use super::CheckPicker;
use super::ComparePicker;
use super::ComparedMethods;
use super::LauncherScreen;
use super::LinkPicker;
use super::PreparedJava;
use super::ReferenceViewer;
use super::ReviewWindowState;
use super::SearchPicker;
use super::SessionLauncherState;
use super::TreeBrowser;
use super::VariantViewer;
use crate::domain::Revision;
use crate::operations::DraftExportReport;
use crate::operations::FilesDefinitionsReport;

#[derive(Debug)]
pub(super) enum Screen {
    Launcher(Box<LauncherScreen>),
    Java(Box<PreparedJava>),
    Review(Box<ReviewWindowState>),
    Checks(Box<CheckPicker>),
    Search(Box<SearchPicker>),
    Export(Box<DraftExportReport>, bool),
    Links(Box<LinkPicker>, Revision),
    Preview(Box<ReferenceViewer>, Revision),
    Browse(Box<TreeBrowser>),
    Compare(Box<ComparePicker>),
    Variants(Box<VariantViewer>),
    Methods(Box<ComparedMethods>),
    Batch(Box<SessionLauncherState>, Box<ComparePicker>),
    Definitions(Box<FilesDefinitionsReport>, Option<Revision>),
}
