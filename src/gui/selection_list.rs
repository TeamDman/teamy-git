use super::ProjectPicker;
use super::PullPicker;
use crate::operations::RepoBrowseReport;
use crate::operations::RepoInspectReport;

#[derive(Clone, Debug)]
pub(super) enum SelectionList {
    Projects(ProjectPicker),
    Pulls(PullPicker),
    Folders(RepoBrowseReport),
    Revisions(RepoInspectReport),
}
