use crate::domain::MethodCoverage;
use crate::domain::MethodKey;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum CompareMethodsAction {
    Show {
        path: Option<RepoRelativePath>,
        method: Option<MethodKey>,
        query: String,
        coverage: Option<MethodCoverage>,
    },
    Open {
        session: SessionId,
        path: RepoRelativePath,
        method: MethodKey,
        expected_view_revision: Revision,
    },
    Dismiss,
}

impl CompareMethodsAction {
    #[must_use]
    pub fn show(path: RepoRelativePath) -> Self {
        Self::Show {
            path: Some(path),
            method: None,
            query: String::new(),
            coverage: None,
        }
    }
}
