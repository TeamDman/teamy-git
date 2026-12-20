use arbitrary::Arbitrary;
use facet::Facet;

/// Where to look for source declarations within a pinned review.
#[derive(Arbitrary, Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum DefinitionScope {
    /// Try changed files first. If nothing matches, search unchanged head files too.
    #[default]
    Auto,
    /// Only inspect the changes in the current comparison.
    Changed,
    /// Search both changed and unchanged files at the pinned Git head.
    Head,
}
