use crate::domain::Revision;
use crate::domain::SessionId;
use facet::Facet;

/// An explicit request for private local notes. Neither the repository nor
/// the network is written when preparing a review.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct DraftExportRequest {
    pub session_id: SessionId,
    pub if_revision: Option<Revision>,
    pub include_quotes: bool,
    pub include_stale: bool,
}
