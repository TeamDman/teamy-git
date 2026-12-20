use crate::domain::BlobId;
use crate::domain::ComparisonIdentity;
use crate::domain::JarChange;
use crate::domain::Revision;
use crate::domain::SessionId;
use facet::Facet;

/// One requested review, including those with no change at this path.
/// A changed-entry snapshot cannot distinguish absent from unchanged.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct MethodTarget {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub comparison: ComparisonIdentity,
    pub target: Option<String>,
    pub base_blob_id: Option<BlobId>,
    pub head_blob_id: Option<BlobId>,
    pub jar: Option<JarChange>,
    pub reviewed: bool,
}
