use arbitrary::Arbitrary;
use facet::Facet;

/// What differed among the participating changes to one destination path.
/// Unchanged reviews supply no evidence about the file on either side.
#[derive(Arbitrary, Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ChangeDifference {
    /// All absent before, multiple resulting entries.
    New,
    /// One existing starting entry, multiple resulting entries.
    Diverged,
    /// Multiple starting entries, one existing resulting entry.
    Converged,
    /// Multiple starting entries, all absent afterwards.
    Removed,
    /// Both starting and resulting entries vary.
    Both,
    /// The entries agree but the operation kinds differ.
    Kind,
}
