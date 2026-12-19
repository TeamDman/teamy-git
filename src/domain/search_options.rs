use super::DiffLine;
use super::DiffSide;
use super::FindOptions;
use facet::Facet;

#[derive(Clone, Debug, Default, Facet, PartialEq, Eq)]
pub struct SearchOptions {
    pub find: FindOptions,
    pub side: Option<DiffSide>,
    pub changes_only: bool,
}

impl SearchOptions {
    #[must_use]
    pub fn includes(&self, line: &DiffLine) -> bool {
        (!self.changes_only || line.is_change())
            && match self.side {
                Some(DiffSide::Base) => line.base_line.is_some(),
                Some(DiffSide::Head) => line.head_line.is_some(),
                None => true,
            }
    }
}
