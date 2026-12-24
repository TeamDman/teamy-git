/// Context-specific section displayed in the Resource nav rail when viewing a Review tab.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum TeamyGitReviewSection {
    #[default]
    Diff,
    Explorer,
    Drafts,
    Checks,
}

impl TeamyGitReviewSection {
    pub(super) const ALL: [Self; 4] = [Self::Diff, Self::Explorer, Self::Drafts, Self::Checks];

    #[must_use]
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Diff => "Diff",
            Self::Explorer => "Files",
            Self::Drafts => "Drafts",
            Self::Checks => "Checks",
        }
    }

    #[must_use]
    pub(super) fn cli_key(self) -> &'static str {
        match self {
            Self::Diff => "diff",
            Self::Explorer => "files",
            Self::Drafts => "drafts",
            Self::Checks => "checks",
        }
    }

    #[must_use]
    pub(super) fn parse_cli(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "diff" | "overview" => Some(Self::Diff),
            "files" | "explorer" => Some(Self::Explorer),
            "drafts" | "comments" => Some(Self::Drafts),
            "checks" => Some(Self::Checks),
            _ => None,
        }
    }
}
