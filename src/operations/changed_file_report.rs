use crate::domain::BlobId;
use crate::domain::FileChangeKind;
use crate::domain::GitFileMode;
use crate::domain::NonAnchorableReason;
use crate::domain::RepoRelativePath;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ChangedFileReport {
    pub path: RepoRelativePath,
    pub old_path: Option<RepoRelativePath>,
    pub change_kind: FileChangeKind,
    pub head_mode: Option<GitFileMode>,
    pub base_blob_id: Option<BlobId>,
    pub head_blob_id: Option<BlobId>,
    pub added_line_count: usize,
    /// Number of contiguous deletion ranges, retained for existing clients.
    pub deletion_count: usize,
    #[facet(default)]
    pub deleted_line_count: usize,
    pub anchorable: bool,
    pub non_anchorable_reason: Option<NonAnchorableReason>,
}
