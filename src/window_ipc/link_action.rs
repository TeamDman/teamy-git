use crate::domain::Revision;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum LinkAction {
    Show {
        headings: bool,
        query: String,
    },
    Heading {
        number: usize,
        expected_view_revision: Revision,
    },
    Follow {
        number: usize,
        expected_view_revision: Revision,
        repo: Option<String>,
    },
    Dismiss,
}
