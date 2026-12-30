use crate::domain::CheckoutKind;
use crate::domain::RepoDirtySummary;
use crate::domain::RepoSyncStatus;
use chrono::DateTime;
use chrono::Utc;
use facet::Facet;
use std::path::PathBuf;

/// Activity, branch, upstream tracking, and working-tree summary for one local Git checkout.
#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct RepoActivityEntry {
    /// Concise display name derived from the checkout directory.
    pub name: String,
    /// Canonical local checkout path.
    pub path: PathBuf,
    /// Whether this checkout is a primary repository or a linked worktree.
    pub checkout_kind: CheckoutKind,
    /// Current branch name, detached short SHA (such as `detached@1e0941f`), or `unborn`.
    pub branch: String,
    /// True when `HEAD` is detached.
    pub is_detached: bool,
    /// Short 7-character `HEAD` commit hash when the repository has at least one commit.
    pub head_short_sha: Option<String>,
    /// Timestamp of the `HEAD` commit when present.
    pub latest_commit_at: Option<DateTime<Utc>>,
    /// First line of the `HEAD` commit message when present.
    pub latest_commit_subject: Option<String>,
    /// Number of commits reachable from `HEAD` within the requested `--since` window,
    /// or `None` when no time window cutoff (`--all`) was applied.
    pub recent_commit_count: Option<usize>,
    /// Upstream tracking and ahead/behind counts.
    pub sync: RepoSyncStatus,
    /// Working-tree and index dirty counts plus newest dirty file modification timestamp.
    pub dirty: RepoDirtySummary,
    /// Newest activity timestamp across `latest_commit_at` and `dirty.dirty_modified_at`.
    pub last_activity_at: Option<DateTime<Utc>>,
}

impl RepoActivityEntry {
    /// Format `last_activity_at` relative to `now` (for example `14m ago`, `3h ago`, `2d ago`).
    #[must_use]
    pub fn format_relative_age(&self, now: DateTime<Utc>) -> String {
        let Some(activity) = self.last_activity_at else {
            return "—".to_owned();
        };
        let delta_secs = activity.timestamp().saturating_sub(now.timestamp());
        let abs = delta_secs.unsigned_abs();
        if abs < 60 {
            if abs == 0 {
                return "just now".to_owned();
            }
            return if delta_secs < 0 {
                format!("{abs}s ago")
            } else {
                format!("in {abs}s")
            };
        }
        let magnitude = if abs < 3_600 {
            format!("{}m", abs / 60)
        } else if abs < 86_400 {
            let hours = abs / 3_600;
            let mins = (abs % 3_600) / 60;
            if mins == 0 {
                format!("{hours}h")
            } else {
                format!("{hours}h {mins}m")
            }
        } else {
            let days = abs / 86_400;
            let hours = (abs % 86_400) / 3_600;
            if days < 14 && hours > 0 {
                format!("{days}d {hours}h")
            } else {
                format!("{days}d")
            }
        };
        if delta_secs < 0 {
            format!("{magnitude} ago")
        } else {
            format!("in {magnitude}")
        }
    }
}
