use super::DiffOptions;
use crate::domain::ClassSelection;
use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;

/// Inspect the same side of a change from two independent pinned comparisons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilesVariantsRequest {
    pub left: SessionId,
    pub right: SessionId,
    pub path: RepoRelativePath,
    pub side: DiffSide,
    pub options: DiffOptions,
    pub class: Option<ClassSelection>,
}
