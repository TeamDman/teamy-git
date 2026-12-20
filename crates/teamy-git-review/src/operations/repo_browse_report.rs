use super::FolderEntry;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct RepoBrowseReport {
    pub path: String,
    /// Marker for the current directory. Repository inspection still validates it.
    #[facet(default)]
    pub git_marker: bool,
    pub parent: Option<String>,
    pub folders: Vec<FolderEntry>,
    /// Names in this directory, present only for JAR browsing.
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub jars: Option<Vec<String>>,
}
