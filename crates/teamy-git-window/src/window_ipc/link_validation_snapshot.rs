use crate::operations::LinkFilter;
use crate::operations::LinkStatus;
use facet::Facet;

/// Public counts and the selected outcome, without document content or addresses.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct LinkValidationSnapshot {
    pub verified: usize,
    pub problems: usize,
    pub unchecked: usize,
    pub filter: LinkFilter,
    pub selected_status: Option<LinkStatus>,
}
