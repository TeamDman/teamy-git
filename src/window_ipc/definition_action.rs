use crate::domain::Revision;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum DefinitionAction {
    Prompt,
    AtCursor {
        jump_if_unique: Option<Revision>,
    },
    Search {
        symbol: String,
        /// Follow the only match if a caller supplied its view revision.
        jump_if_unique: Option<Revision>,
    },
    Outline,
    Rank,
    Pick {
        number: usize,
        expected_view_revision: Revision,
    },
    Dismiss,
}
