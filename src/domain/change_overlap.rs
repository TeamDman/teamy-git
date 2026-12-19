use arbitrary::Arbitrary;
use facet::Facet;

/// How a destination path appears in the selected comparisons. Absence
/// means this path was not changed, with no inference about file existence.
#[derive(Arbitrary, Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ChangeOverlap {
    /// One identical change in every selected review.
    Common,
    /// One identical change in several but fewer than all selected reviews.
    Subset,
    /// A change in just one selected review.
    Unique,
    /// More than one distinct change to the same path.
    Different,
}
