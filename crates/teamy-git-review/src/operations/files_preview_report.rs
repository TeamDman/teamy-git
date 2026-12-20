use crate::domain::BlobId;
use crate::domain::DiffLine;
use crate::domain::DiffSide;
use crate::domain::GitObjectId;
use crate::domain::LineRange;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use facet::Facet;

#[derive(Debug, Facet, PartialEq, Eq)]
pub struct FilesPreviewReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub provenance: StateProvenance,
    pub origin: RepoRelativePath,
    pub link: Option<usize>,
    pub repository: String,
    /// For a direct path, the chosen side of the diff. For links, the origin side.
    #[facet(default)]
    pub side: DiffSide,
    pub commit: GitObjectId,
    pub path: RepoRelativePath,
    pub blob_id: BlobId,
    pub line_count: usize,
    pub focus: Option<LineRange>,
    pub heading: Option<usize>,
    /// Source rows in the target file, numbered independently of the review.
    pub lines: Vec<DiffLine>,
}
