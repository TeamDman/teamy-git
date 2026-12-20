use arbitrary::Arbitrary;
use facet::Facet;

/// Membership is by JVM method name and descriptor. This filter makes
/// no assertion that the underlying edits are byte-identical.
#[derive(Arbitrary, Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum MethodCoverage {
    /// The method changed in every requested review.
    Every,
    /// The method changed in some of the requested reviews.
    Subset,
}
