use super::ProjectPicker;
use crate::operations::RepoBrowseReport;
use crate::operations::RepoInspectReport;

#[derive(Clone, Debug)]
pub(super) enum SelectionList {
    Projects(ProjectPicker),
    Folders(RepoBrowseReport),
    Revisions(RepoInspectReport),
}
