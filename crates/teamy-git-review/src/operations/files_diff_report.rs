use crate::domain::BlobId;
use crate::domain::ClassDisplay;
use crate::domain::DiffLine;
use crate::domain::DiffRow;
use crate::domain::EolMode;
use crate::domain::FileChangeKind;
use crate::domain::GitFileMode;
use crate::domain::JarChange;
use crate::domain::NonAnchorableReason;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FilesDiffReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub path: RepoRelativePath,
    pub old_path: Option<RepoRelativePath>,
    pub change_kind: FileChangeKind,
    pub base_text_unavailable: bool,
    #[facet(default)]
    pub eol: EolMode,
    /// Matched lines with different original terminators, before folding.
    #[facet(default)]
    pub aligned_crlf_lines: usize,
    #[facet(default)]
    pub base_mode: Option<GitFileMode>,
    #[facet(default)]
    pub head_mode: Option<GitFileMode>,
    pub base_blob_id: Option<BlobId>,
    pub head_blob_id: Option<BlobId>,
    pub non_anchorable_reason: Option<NonAnchorableReason>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub jar: Option<JarChange>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub class: Option<Box<ClassDisplay>>,
    pub lines: Vec<DiffLine>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub split_rows: Option<Vec<DiffRow>>,
    pub provenance: StateProvenance,
}
