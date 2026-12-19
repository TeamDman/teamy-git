use super::ChangedFileReport;
use super::ContentCounts;
use crate::domain::ComparisonIdentity;
use crate::domain::JarCounts;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FilesListReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub provenance: StateProvenance,
    pub comparison: ComparisonIdentity,
    #[facet(default)]
    pub content_counts: ContentCounts,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub jar_counts: Option<JarCounts>,
    pub files: Vec<ChangedFileReport>,
}
