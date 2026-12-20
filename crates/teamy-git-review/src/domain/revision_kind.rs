use arbitrary::Arbitrary;
use facet::Facet;

/// Local revision categories shared by repo inspect and the launcher.
#[derive(Arbitrary, Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum RevisionKind {
    #[default]
    All,
    Branch,
    Tag,
    Remote,
    Commit,
}

impl RevisionKind {
    /// Classify a full branch, tag or remote name returned by repo inspect.
    #[must_use]
    pub fn reference(name: &str) -> Self {
        if name.starts_with("refs/tags/") {
            Self::Tag
        } else if name.starts_with("refs/remotes/") {
            Self::Remote
        } else {
            Self::Branch
        }
    }

    #[must_use]
    pub fn includes(self, kind: Self) -> bool {
        self == Self::All || self == kind
    }
}
