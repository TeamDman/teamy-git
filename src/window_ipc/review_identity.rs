use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ReviewIdentity {
    pub session_id: SessionId,
    pub view_id: ViewId,
    pub session_revision: Revision,
    pub view_revision: Revision,
}
