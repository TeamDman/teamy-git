use super::FolderPairPicker;
use super::ProjectPicker;
use super::PullPicker;
use crate::operations::RepoBrowseReport;
use crate::operations::RepoInspectReport;

#[derive(Clone, Debug)]
pub(super) enum SelectionList {
    Projects(ProjectPicker),
    Pairs(FolderPairPicker),
    Pulls(PullPicker),
    Folders(RepoBrowseReport),
    Revisions(RepoInspectReport),
}
