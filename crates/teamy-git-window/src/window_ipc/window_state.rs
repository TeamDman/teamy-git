use super::ReviewIdentity;
use facet::Facet;

/// The visible surface of one native window. Switching surfaces never changes its ID.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(tag = "state")]
#[repr(u8)]
pub enum WindowState {
    Launcher { saved_session_count: usize },
    Review(ReviewIdentity),
}

impl WindowState {
    #[must_use]
    pub fn review(&self) -> Option<&ReviewIdentity> {
        match self {
            Self::Launcher { .. } => None,
            Self::Review(review) => Some(review),
        }
    }
}
