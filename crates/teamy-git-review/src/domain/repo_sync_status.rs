use facet::Facet;

/// Upstream tracking and divergence state for a repository's current checkout.
#[derive(Clone, Debug, Default, PartialEq, Eq, Facet)]
pub struct RepoSyncStatus {
    /// Whether the repository configures at least one Git remote.
    pub has_remote: bool,
    /// Whether the current branch resolves to an existing upstream tracking reference.
    pub has_upstream: bool,
    /// Short name of the resolved upstream tracking branch when present (for example `origin/main`).
    pub upstream_branch: Option<String>,
    /// Number of commits reachable from `HEAD` but not from the upstream tracking reference.
    pub ahead: usize,
    /// Number of commits reachable from the upstream tracking reference but not from `HEAD`.
    pub behind: usize,
}

impl RepoSyncStatus {
    /// True when the checkout has local commits ahead of upstream or lacks upstream tracking.
    #[must_use]
    pub const fn is_unpushed(&self) -> bool {
        self.ahead > 0 || !self.has_upstream
    }

    /// Concise human-readable sync status for CLI and table display.
    #[must_use]
    pub fn summary_label(&self) -> String {
        if !self.has_remote {
            "no remote".to_owned()
        } else if !self.has_upstream {
            "no upstream".to_owned()
        } else if self.ahead == 0 && self.behind == 0 {
            "in sync".to_owned()
        } else if self.ahead > 0 && self.behind > 0 {
            format!("↑{} ↓{}", self.ahead, self.behind)
        } else if self.ahead > 0 {
            format!("↑{} ahead", self.ahead)
        } else {
            format!("↓{} behind", self.behind)
        }
    }

    /// Coarse grouping category for UI tables.
    #[must_use]
    pub const fn category_label(&self) -> &'static str {
        if !self.has_remote {
            "No remote"
        } else if !self.has_upstream {
            "No upstream"
        } else if self.ahead > 0 && self.behind > 0 {
            "Diverged"
        } else if self.ahead > 0 {
            "Ahead"
        } else if self.behind > 0 {
            "Behind"
        } else {
            "In sync"
        }
    }
}
