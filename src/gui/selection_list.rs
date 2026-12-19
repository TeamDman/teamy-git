use crate::operations::RepoBrowseReport;
use crate::operations::RepoInspectReport;

#[derive(Clone, Debug)]
pub(super) enum SelectionList {
    Folders(RepoBrowseReport),
    Revisions(RepoInspectReport),
}
