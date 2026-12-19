use crate::domain::Revision;
use crate::domain::SearchOptions;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum SearchAction {
    Prompt,
    Run {
        options: SearchOptions,
        offset: usize,
    },
    Page {
        forward: bool,
    },
    Pick {
        number: usize,
        expected_view_revision: Revision,
    },
    Dismiss,
}
