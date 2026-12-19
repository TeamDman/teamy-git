use super::LineRange;
use super::MethodKey;
use facet::Facet;
use teamy_git_vineflower::VineflowerProvenance;

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct JavaSourceStatus {
    pub provenance: VineflowerProvenance,
    pub mapped_methods: usize,
    pub method_focused: bool,
    pub identical_text: bool,
    /// One or both complete generated files could not be parsed cleanly.
    pub syntax_errors: bool,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub fallback: Option<String>,
}

/// Inclusive line numbers in the complete decompiled class on each side.
#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct JavaMethodRange {
    pub method: MethodKey,
    pub base: Option<LineRange>,
    pub head: Option<LineRange>,
}
