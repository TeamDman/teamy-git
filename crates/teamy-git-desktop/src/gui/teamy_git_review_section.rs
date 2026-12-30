use crate::domain::ExplorerLayout;

/// Context-specific section displayed in the Resource nav rail below the Review Resource header,
/// following the Azure Storage Browser resource pattern.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum TeamyGitReviewSection {
    Overview,
    #[default]
    ChangeList,
    ChangeTree,
    Reader,
    Drafts,
    Checks,
}

impl TeamyGitReviewSection {
    pub(super) const ALL: [Self; 6] = [
        Self::Overview,
        Self::ChangeList,
        Self::ChangeTree,
        Self::Reader,
        Self::Drafts,
        Self::Checks,
    ];

    #[must_use]
    pub(super) const fn for_layout(layout: ExplorerLayout) -> Self {
        match layout {
            ExplorerLayout::List => Self::ChangeList,
            ExplorerLayout::Tree => Self::ChangeTree,
        }
    }

    #[must_use]
    pub(super) const fn explorer_layout(self) -> Option<ExplorerLayout> {
        match self {
            Self::ChangeList => Some(ExplorerLayout::List),
            Self::ChangeTree => Some(ExplorerLayout::Tree),
            Self::Overview | Self::Reader | Self::Drafts | Self::Checks => None,
        }
    }

    #[must_use]
    pub(super) const fn is_changes_view(self) -> bool {
        matches!(self, Self::ChangeList | Self::ChangeTree)
    }

    #[must_use]
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::ChangeList => "Change list",
            Self::ChangeTree => "Change tree",
            Self::Reader => "Reader",
            Self::Drafts => "Drafts",
            Self::Checks => "Checks",
        }
    }

    #[must_use]
    pub(super) fn cli_key(self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::ChangeList => "list",
            Self::ChangeTree => "tree",
            Self::Reader => "reader",
            Self::Drafts => "drafts",
            Self::Checks => "checks",
        }
    }

    #[must_use]
    pub(super) fn parse_cli(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "overview" => Some(Self::Overview),
            "list" | "change-list" | "files" | "diff" | "explorer" => Some(Self::ChangeList),
            "tree" | "change-tree" | "folder-tree" => Some(Self::ChangeTree),
            "reader" => Some(Self::Reader),
            "drafts" | "comments" => Some(Self::Drafts),
            "checks" => Some(Self::Checks),
            _ => None,
        }
    }
}
