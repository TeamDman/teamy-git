use super::LinkValidation;
use crate::document::DocumentHeading;
use crate::document::DocumentLink;
use crate::domain::BlobId;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FilesLinksReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub path: RepoRelativePath,
    pub head_blob_id: BlobId,
    pub headings: Vec<DocumentHeading>,
    pub links: Vec<DocumentLink>,
    pub links_truncated: bool,
    #[facet(default, skip_serializing_if = Option::is_none)]
    pub validation: Option<LinkValidation>,
    pub provenance: StateProvenance,
}
