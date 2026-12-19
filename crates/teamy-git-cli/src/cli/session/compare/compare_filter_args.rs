use crate::domain::ChangeDifference;
use crate::domain::ChangeOverlap;
use crate::domain::CompareFilter;
use crate::domain::FileChangeKind;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct CompareFilterArgs {
    /// Filter by current or former path, matching all words.
    #[facet(args::named)]
    pub query: Option<String>,
    /// Select paths containing an added, modified, deleted or renamed change.
    #[facet(args::named)]
    pub kind: Option<FileChangeKind>,
    /// Select common, subset, unique or different changes.
    #[facet(args::named)]
    pub overlap: Option<ChangeOverlap>,
    /// Narrow Different to new, diverged, converged, removed, both or kind.
    #[facet(args::named)]
    pub difference: Option<ChangeDifference>,
    /// Only paths with a variant still pending in every review that has it.
    #[facet(args::named, default)]
    pub unseen: bool,
}

impl CompareFilterArgs {
    pub(crate) fn filters_changes(&self) -> bool {
        self.kind.is_some() || self.overlap.is_some() || self.difference.is_some() || self.unseen
    }

    pub(crate) fn into_filter(self) -> eyre::Result<CompareFilter> {
        CompareFilter {
            query: self.query.unwrap_or_default(),
            kind: self.kind,
            overlap: self.overlap,
            unseen: self.unseen,
            difference: None,
        }
        .with_difference(self.difference)
    }
}
