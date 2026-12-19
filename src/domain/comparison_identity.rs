use super::GitObjectId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ComparisonIdentity {
    pub base: GitObjectId,
    pub merge_base: GitObjectId,
    pub head: GitObjectId,
}
