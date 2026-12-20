use super::FolderPairPicker;
use super::FolderPicker;
use super::ProjectPicker;
use super::PullPicker;
use super::RevisionPicker;

#[derive(Clone, Debug)]
pub(super) enum SelectionList {
    Projects(ProjectPicker),
    Pairs(FolderPairPicker),
    Pulls(PullPicker),
    Folders(Box<FolderPicker>),
    Revisions(Box<RevisionPicker>),
}
