use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum BrowseAction {
    List {
        #[facet(default)]
        side: DiffSide,
        directory: Option<RepoRelativePath>,
        query: String,
        recursive: bool,
        offset: usize,
    },
    Page {
        forward: bool,
    },
    Pick {
        number: usize,
        expected_view_revision: Revision,
    },
    Parent,
    Resume,
    Dismiss,
}

impl BrowseAction {
    #[must_use]
    pub fn directory(path: Option<RepoRelativePath>, side: DiffSide) -> Self {
        Self::List {
            side,
            directory: path,
            query: String::new(),
            recursive: false,
            offset: 0,
        }
    }
}
