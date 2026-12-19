use crate::PullRef;
use facet::Facet;

/// Read only fields the picker and review need. PR bodies and comments are never stored here.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct PullSummary {
    pub number: u64,
    pub title: String,
    pub state: String,
    #[facet(default)]
    pub draft: bool,
    pub base: PullRef,
    pub head: PullRef,
}
