use super::DiffLayout;
use super::EolMode;
use super::WordWrap;
use facet::Facet;

/// Source presentation for one saved view. None keeps all unchanged lines.
#[derive(Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(deny_unknown_fields)]
pub struct DiffSettings {
    #[facet(default)]
    pub layout: DiffLayout,
    #[facet(default)]
    pub context: Option<usize>,
    #[facet(default)]
    pub wrap: WordWrap,
    #[facet(default,skip_serializing_if=EolMode::is_exact)]
    pub eol: EolMode,
}

impl DiffSettings {
    #[must_use]
    pub const fn is_default(&self) -> bool {
        matches!(self.layout, DiffLayout::Unified)
            && self.context.is_none()
            && matches!(self.wrap, WordWrap::Auto)
            && self.eol.is_exact()
    }
}
