use crate::domain::Revision;
use facet::Facet;
use teamy_git_checks::ReviewTopic;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum CheckAction {
    Open {
        current_file: bool,
        include_new_throws: bool,
        topic: Option<ReviewTopic>,
        focus: Option<String>,
    },
    Pick {
        number: usize,
        expected_view_revision: Revision,
    },
    Dismiss,
}

impl CheckAction {
    #[must_use]
    pub fn open() -> Self {
        Self::Open {
            current_file: false,
            include_new_throws: false,
            topic: None,
            focus: None,
        }
    }
}
