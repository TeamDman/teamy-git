use teamy_git_review::domain::ActivityWindow;

/// Preset lookback timeframes shown in the Repos Activity toolbar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum ReposActivityTimeframe {
    Hours24,
    #[default]
    Hours48,
    Days7,
    Days30,
    All,
}

impl ReposActivityTimeframe {
    pub(super) const ALL: [Self; 5] = [
        Self::Hours24,
        Self::Hours48,
        Self::Days7,
        Self::Days30,
        Self::All,
    ];

    #[must_use]
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Hours24 => "24h",
            Self::Hours48 => "48h",
            Self::Days7 => "7d",
            Self::Days30 => "30d",
            Self::All => "All",
        }
    }

    #[must_use]
    pub(super) fn window(self) -> Option<ActivityWindow> {
        match self {
            Self::Hours24 => ActivityWindow::from_hours(24).ok(),
            Self::Hours48 => Some(ActivityWindow::default()),
            Self::Days7 => ActivityWindow::from_days(7).ok(),
            Self::Days30 => ActivityWindow::from_days(30).ok(),
            Self::All => None,
        }
    }
}
