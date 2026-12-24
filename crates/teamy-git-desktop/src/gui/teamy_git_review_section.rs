/// Context-specific section displayed in the Resource nav rail below the Review Resource header,
/// following the Azure Storage Browser resource pattern.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum TeamyGitReviewSection {
    Overview,
    #[default]
    Files,
    Drafts,
    Checks,
}

impl TeamyGitReviewSection {
    pub(super) const ALL: [Self; 4] = [Self::Overview, Self::Files, Self::Drafts, Self::Checks];

    #[must_use]
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Files => "Files",
            Self::Drafts => "Drafts",
            Self::Checks => "Checks",
        }
    }

    #[must_use]
    pub(super) fn cli_key(self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::Files => "files",
            Self::Drafts => "drafts",
            Self::Checks => "checks",
        }
    }

    #[must_use]
    pub(super) fn parse_cli(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "overview" => Some(Self::Overview),
            "files" | "diff" | "explorer" => Some(Self::Files),
            "drafts" | "comments" => Some(Self::Drafts),
            "checks" => Some(Self::Checks),
            _ => None,
        }
    }
}
