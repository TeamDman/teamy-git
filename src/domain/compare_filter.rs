use super::ChangeOverlap;
use super::FileChangeKind;
use super::FileFilter;
use facet::Facet;

#[derive(Clone, Debug, Default, Facet, PartialEq, Eq)]
pub struct CompareFilter {
    pub query: String,
    pub kind: Option<FileChangeKind>,
    pub overlap: Option<ChangeOverlap>,
    pub unseen: bool,
}

impl CompareFilter {
    pub(crate) fn paths(&self) -> FileFilter {
        FileFilter {
            query: self.query.clone(),
            kind: self.kind,
            status: None,
        }
    }
}
