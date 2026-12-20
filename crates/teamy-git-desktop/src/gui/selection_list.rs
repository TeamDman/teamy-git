use super::FolderPairPicker;
use super::ProjectPicker;
use super::PullPicker;
use super::RevisionPicker;
use crate::operations::RepoBrowseReport;

#[derive(Clone, Debug)]
pub(super) enum SelectionList {
    Projects(ProjectPicker),
    Pairs(FolderPairPicker),
    Pulls(PullPicker),
    Folders(RepoBrowseReport),
    Revisions(Box<RevisionPicker>),
}
