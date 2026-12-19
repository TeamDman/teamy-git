use super::LinkCheck;
use facet::Facet;

/// Unchecked includes external addresses and targets not available locally.
/// A missing path in a changes-only folder snapshot is inconclusive.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct LinkValidation {
    pub verified: usize,
    pub problems: usize,
    pub unchecked: usize,
    pub results: Vec<LinkCheck>,
}
