use super::DiffLayout;
use facet::Facet;

/// Source presentation for one saved view. None keeps all unchanged lines.
#[derive(Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(deny_unknown_fields)]
pub struct DiffSettings {
    #[facet(default)]
    pub layout: DiffLayout,
    #[facet(default)]
    pub context: Option<usize>,
}

impl DiffSettings {
    #[must_use]
    pub const fn is_default(&self) -> bool {
        matches!(self.layout, DiffLayout::Unified) && self.context.is_none()
    }
}
