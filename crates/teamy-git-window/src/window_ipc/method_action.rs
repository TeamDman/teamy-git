use crate::domain::Revision;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum MethodAction {
    Open {
        query: String,
    },
    Pick {
        number: usize,
        expected_view_revision: Revision,
    },
    All {
        expected_view_revision: Revision,
    },
    Dismiss,
}
impl MethodAction {
    #[must_use]
    pub fn open() -> Self {
        Self::Open {
            query: String::new(),
        }
    }
}
