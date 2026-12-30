use facet::Facet;
use std::fmt;

/// Backend that discovered the local Git checkouts inspected for an activity report.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Facet)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum RepoActivityDiscoverySource {
    /// Machine-wide `.git` discovery via the published Teamy MFT index.
    #[default]
    TeamyMft,
    /// Graceful fallback via `locate-git-projects-on-my-computer`.
    LocateGitProjects,
    /// Direct filesystem traversal of caller-specified `--root` directories.
    ExplicitRoots,
}

impl RepoActivityDiscoverySource {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TeamyMft => "teamy-mft",
            Self::LocateGitProjects => "locate-git-projects",
            Self::ExplicitRoots => "explicit-roots",
        }
    }
}

impl fmt::Display for RepoActivityDiscoverySource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
