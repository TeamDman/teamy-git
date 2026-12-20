use super::CompareMethodsAction;
use super::VariantAction;
use crate::domain::CompareFilter;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum CompareAction {
    Resume,
    Choose {
        sessions: Vec<SessionId>,
        query: String,
    },
    Run {
        sessions: Vec<SessionId>,
        filter: CompareFilter,
        path: Option<RepoRelativePath>,
    },
    Open {
        session: SessionId,
        path: RepoRelativePath,
        expected_view_revision: Revision,
    },
    Variants(VariantAction),
    Methods(CompareMethodsAction),
    Dismiss,
}
