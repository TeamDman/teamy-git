use super::ChangeVariant;
use crate::domain::ChangeOverlap;
use crate::domain::RepoRelativePath;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ComparedPath {
    pub path: RepoRelativePath,
    pub overlap: ChangeOverlap,
    pub variants: Vec<ChangeVariant>,
}
