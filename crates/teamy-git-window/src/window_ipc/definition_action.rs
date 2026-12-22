use crate::domain::DefinitionScope;
use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum DefinitionAction {
    Prompt,
    Resume,
    AtCursor {
        #[facet(default)]
        scope: DefinitionScope,
        jump_if_unique: Option<Revision>,
    },
    Search {
        #[facet(default)]
        side: DiffSide,
        #[facet(default)]
        scope: DefinitionScope,
        symbol: String,
        /// Follow the only match if a caller supplied its view revision.
        jump_if_unique: Option<Revision>,
    },
    Outline,
    FilterOutline {
        #[facet(default)]
        side: Option<DiffSide>,
        query: String,
    },
    Rank,
    Pick {
        number: usize,
        expected_view_revision: Revision,
    },
    Dismiss,
    RebuildSfm {
        expected_view_revision: Revision,
    },
    PickSfm {
        number: usize,
        expected_view_revision: Revision,
    },
    PromptOn {
        side: DiffSide,
    },
    FollowSfm {
        tab: u64,
        path: RepoRelativePath,
        line: usize,
        column: usize,
        #[facet(default)]
        split: bool,
        expected_view_revision: Revision,
    },
}
