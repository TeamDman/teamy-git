use super::BaseDeletionIndicator;
use super::BlobId;
use super::DiffSide;
use super::FileChangeKind;
use super::GitFileMode;
use super::LineRange;
use super::RepoRelativePath;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: RepoRelativePath,
    pub old_path: Option<RepoRelativePath>,
    pub change_kind: FileChangeKind,
    #[facet(default)]
    pub base_mode: Option<GitFileMode>,
    pub head_mode: Option<GitFileMode>,
    pub base_blob_id: Option<BlobId>,
    pub head_blob_id: Option<BlobId>,
    pub added_lines: Vec<LineRange>,
    pub deletions: Vec<BaseDeletionIndicator>,
}

impl ChangedFile {
    #[must_use]
    pub fn blob_id(&self, side: DiffSide) -> Option<&BlobId> {
        match side {
            DiffSide::Base => self.base_blob_id.as_ref(),
            DiffSide::Head => self.head_blob_id.as_ref(),
        }
    }

    #[must_use]
    pub fn mode(&self, side: DiffSide) -> Option<GitFileMode> {
        match side {
            DiffSide::Base => self.base_mode,
            DiffSide::Head => self.head_mode,
        }
    }
}
