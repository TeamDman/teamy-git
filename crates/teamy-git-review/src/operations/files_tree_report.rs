use super::TreeRow;
use crate::domain::ComparisonIdentity;
use crate::domain::FileFilter;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FilesTreeReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub comparison: ComparisonIdentity,
    pub view_id: ViewId,
    pub view_revision: Revision,
    pub filter: FileFilter,
    pub file_count: usize,
    pub visible_rows: usize,
    pub offset: usize,
    pub rows: Vec<TreeRow>,
    pub provenance: StateProvenance,
}
