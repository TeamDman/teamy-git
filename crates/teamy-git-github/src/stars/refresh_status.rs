use facet::Facet;

/// Only Complete and Partial authorize a new snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Facet)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum RefreshStatus {
    Complete,
    Partial,
    Failed,
    RateLimited,
    VisibilityUnknown,
    Cancelled,
    Busy,
}

impl RefreshStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Partial => "partial",
            Self::Failed => "failed",
            Self::RateLimited => "rate-limited",
            Self::VisibilityUnknown => "visibility-unknown",
            Self::Cancelled => "cancelled",
            Self::Busy => "busy",
        }
    }

    #[must_use]
    pub fn committed(self) -> bool {
        matches!(self, Self::Complete | Self::Partial)
    }
}
