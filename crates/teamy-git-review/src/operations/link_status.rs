use facet::Facet;

/// What the pinned trees can establish about a Markdown destination.
#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[repr(u8)]
pub enum LinkStatus {
    Verified,
    MissingFile,
    UnresolvedFragment,
    OutsideFile,
    MissingCommit,
    OutsideSnapshot,
    External,
    Unsupported,
    Unavailable,
    LimitReached,
}

impl LinkStatus {
    #[must_use]
    pub fn is_problem(self) -> bool {
        matches!(
            self,
            Self::MissingFile | Self::UnresolvedFragment | Self::OutsideFile
        )
    }
}
