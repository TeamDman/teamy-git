use super::FolderEntry;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct RepoBrowseReport {
    pub path: String,
    pub parent: Option<String>,
    pub folders: Vec<FolderEntry>,
}
