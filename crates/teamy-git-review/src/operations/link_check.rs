use super::LinkStatus;
use crate::domain::BlobId;
use crate::domain::LineRange;
use facet::Facet;

/// The number is the same one used by files preview and window links.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct LinkCheck {
    pub number: usize,
    pub status: LinkStatus,
    pub blob_id: Option<BlobId>,
    pub line_count: Option<usize>,
    pub focus: Option<LineRange>,
}
