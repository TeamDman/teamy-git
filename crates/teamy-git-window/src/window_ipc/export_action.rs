use crate::domain::Revision;
use facet::Facet;

#[derive(Copy, Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ExportAction {
    Show {
        expected_session_revision: Option<Revision>,
        include_quotes: bool,
        include_stale: bool,
    },
    Copy {
        expected_session_revision: Revision,
        include_quotes: bool,
        include_stale: bool,
    },
    Dismiss,
}
