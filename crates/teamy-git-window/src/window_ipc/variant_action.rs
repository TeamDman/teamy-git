use crate::domain::DiffSide;
use crate::domain::DiffUpdate;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::domain::SourceTarget;
use facet::Facet;

/// A transient, read-only comparison within the currently selected result.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum VariantAction {
    Show {
        path: Option<RepoRelativePath>,
        left: Option<SessionId>,
        right: Option<SessionId>,
        side: Option<DiffSide>,
    },
    Swap,
    Set(DiffUpdate),
    Jump(SourceTarget),
    Expand {
        right_line: usize,
    },
    Dismiss,
}

impl Default for VariantAction {
    fn default() -> Self {
        Self::Show {
            path: None,
            left: None,
            right: None,
            side: None,
        }
    }
}
