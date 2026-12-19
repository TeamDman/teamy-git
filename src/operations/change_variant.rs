use crate::domain::BlobId;
use crate::domain::ChangedFile;
use crate::domain::FileChangeKind;
use crate::domain::GitFileMode;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use facet::Facet;

/// Exact identity within a single destination path. Line counts, hunks
/// and rendered text cannot distinguish all changes to modes or raw bytes.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ChangeVariant {
    pub old_path: Option<RepoRelativePath>,
    pub change_kind: FileChangeKind,
    pub base_mode: Option<GitFileMode>,
    pub head_mode: Option<GitFileMode>,
    pub base_blob_id: Option<BlobId>,
    pub head_blob_id: Option<BlobId>,
    pub sessions: Vec<SessionId>,
    pub reviewed_in: Vec<SessionId>,
}

impl ChangeVariant {
    pub(super) fn new(file: ChangedFile) -> Self {
        Self {
            old_path: file.old_path,
            change_kind: file.change_kind,
            base_mode: file.base_mode,
            head_mode: file.head_mode,
            base_blob_id: file.base_blob_id,
            head_blob_id: file.head_blob_id,
            sessions: Vec::new(),
            reviewed_in: Vec::new(),
        }
    }

    pub(super) fn matches(&self, file: &ChangedFile) -> bool {
        self.old_path == file.old_path
            && self.change_kind == file.change_kind
            && self.base_mode == file.base_mode
            && self.head_mode == file.head_mode
            && self.base_blob_id == file.base_blob_id
            && self.head_blob_id == file.head_blob_id
    }
}
