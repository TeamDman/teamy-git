use crate::domain::FileChangeKind;
use facet::Facet;

#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(tag = "kind")]
#[repr(u8)]
pub enum TreeEntry {
    Folder { expanded: bool },
    File { change_kind: FileChangeKind },
}
