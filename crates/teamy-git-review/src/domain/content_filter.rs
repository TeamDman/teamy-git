use super::JavaFormatting;
use super::TextEquivalence;
use arbitrary::Arbitrary;
use facet::Facet;

/// Optional partition of the exact changed file list. No file is marked
/// reviewed, and the diff always retains the original text and line numbers.
#[derive(Arbitrary, Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ContentFilter {
    /// Everything except the two equivalent categories below, including binary and mode changes.
    Other,
    /// A recognized banner, line terminators, or both are the only differences.
    Equivalent,
    /// A recognized generated banner, possibly accompanied by newline changes.
    Banner,
    /// The only differences are CRLF vs LF or one final newline.
    Endings,
    /// Only changes between matching Java tokens, with or without a banner.
    JavaSpacing,
    /// Everything remaining after excluding recognized formatting changes.
    Unclassified,
    /// Matching Rust syntax, with selected formatting transformations.
    RustFormatting,
}

impl ContentFilter {
    #[must_use]
    pub fn matches(
        self,
        evidence: Option<TextEquivalence>,
        spacing: Option<JavaFormatting>,
        rust_formatting: bool,
    ) -> bool {
        match self {
            Self::Other => evidence.is_none(),
            Self::JavaSpacing => spacing.is_some(),
            Self::RustFormatting => rust_formatting,
            Self::Unclassified => evidence.is_none() && spacing.is_none() && !rust_formatting,
            Self::Equivalent => evidence.is_some(),
            Self::Banner => evidence.is_some_and(|detail| detail.banner_side.is_some()),
            Self::Endings => evidence.is_some_and(|detail| detail.banner_side.is_none()),
        }
    }
}
