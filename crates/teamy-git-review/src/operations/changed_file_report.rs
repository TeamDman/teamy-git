use crate::domain::BlobId;
use crate::domain::ChangedFile;
use crate::domain::DiffSide;
use crate::domain::FileChangeKind;
use crate::domain::GitFileMode;
use crate::domain::JarChange;
use crate::domain::JavaFormatting;
use crate::domain::NonAnchorableReason;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::TextEquivalence;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ChangedFileReport {
    pub path: RepoRelativePath,
    pub old_path: Option<RepoRelativePath>,
    pub change_kind: FileChangeKind,
    #[facet(default, skip_serializing_if = ReviewStatus::is_pending)]
    pub status: ReviewStatus,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub jar: Option<JarChange>,
    #[facet(default)]
    pub base_mode: Option<GitFileMode>,
    pub head_mode: Option<GitFileMode>,
    pub base_blob_id: Option<BlobId>,
    pub head_blob_id: Option<BlobId>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub text_equivalence: Option<TextEquivalence>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub java_spacing: Option<JavaFormatting>,
    #[facet(default)]
    pub rust_formatting: bool,
    pub added_line_count: usize,
    /// Number of contiguous deletion ranges, retained for existing clients.
    pub deletion_count: usize,
    #[facet(default)]
    pub deleted_line_count: usize,
    #[facet(default)]
    pub base_anchorable: bool,
    /// Whether the head accepts text anchors.
    pub anchorable: bool,
    pub non_anchorable_reason: Option<NonAnchorableReason>,
}

impl ChangedFileReport {
    #[must_use]
    pub fn blob_id(&self, side: DiffSide) -> Option<&BlobId> {
        match side {
            DiffSide::Base => self.base_blob_id.as_ref(),
            DiffSide::Head => self.head_blob_id.as_ref(),
        }
    }

    /// The actual repository path on one side of the diff, including old names.
    #[must_use]
    pub fn path_on(&self, side: DiffSide) -> Option<&RepoRelativePath> {
        self.blob_id(side)?;
        Some(match side {
            DiffSide::Base => self.old_path.as_ref().unwrap_or(&self.path),
            DiffSide::Head => &self.path,
        })
    }

    /// Reconstruct the entry before reading hunk information for the selected file.
    #[must_use]
    pub fn entry(&self) -> ChangedFile {
        ChangedFile {
            path: self.path.clone(),
            old_path: self.old_path.clone(),
            change_kind: self.change_kind,
            base_mode: self.base_mode,
            head_mode: self.head_mode,
            base_blob_id: self.base_blob_id.clone(),
            head_blob_id: self.head_blob_id.clone(),
            added_lines: Vec::new(),
            deletions: Vec::new(),
        }
    }
}
