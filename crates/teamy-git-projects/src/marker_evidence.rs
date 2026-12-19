use crate::MarkerKind;
use facet::Facet;

#[derive(Facet, Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MarkerEvidence {
    pub kind: MarkerKind,
    pub path: String,
}
