use super::ChangeOverlap;
use super::FileChangeKind;
use facet::Facet;

#[derive(Clone, Debug, Default, Facet, PartialEq, Eq)]
pub struct CompareFilter {
    pub query: String,
    pub kind: Option<FileChangeKind>,
    pub overlap: Option<ChangeOverlap>,
    pub unseen: bool,
}
