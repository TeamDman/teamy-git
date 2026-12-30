use chrono::DateTime;
use chrono::Utc;
use eframe::egui::Id;
use facet::Facet;
use teamy_git_review::domain::CheckoutKind;
use teamy_git_review::operations::RepoActivityEntry;

/// Flattened, Facet-reflected table row for the `Repos Activity` virtualized table.
#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub(super) struct TeamyGitRepoActivityRow {
    pub name: String,
    pub path_text: String,
    pub checkout_kind: String,
    pub is_worktree: bool,
    pub last_activity_at: Option<DateTime<Utc>>,
    pub branch: String,
    pub status: String,
    pub is_dirty: bool,
    pub sync: String,
    pub is_unpushed: bool,
    pub recent_commits: String,
    pub recent_commit_count: Option<usize>,
    pub head_short_sha: String,
    pub upstream_branch: String,
}

impl TeamyGitRepoActivityRow {
    #[must_use]
    pub(super) fn from_entry(entry: &RepoActivityEntry) -> Self {
        let path_text = entry.path.display().to_string();
        let recent_commits = match (
            entry.recent_commit_count,
            entry.latest_commit_subject.as_deref(),
        ) {
            (Some(count), Some(subject)) => format!("{count} · {subject}"),
            (Some(count), None) => format!("{count}"),
            (None, Some(subject)) => subject.to_owned(),
            (None, None) => "No commits".to_owned(),
        };
        Self {
            name: entry.name.clone(),
            path_text,
            checkout_kind: entry.checkout_kind.label().to_owned(),
            is_worktree: entry.checkout_kind == CheckoutKind::LinkedWorktree,
            last_activity_at: entry.last_activity_at,
            branch: entry.branch.clone(),
            status: entry.dirty.summary_label(),
            is_dirty: entry.dirty.is_dirty,
            sync: entry.sync.summary_label(),
            is_unpushed: entry.sync.is_unpushed(),
            recent_commits,
            recent_commit_count: entry.recent_commit_count,
            head_short_sha: entry
                .head_short_sha
                .clone()
                .unwrap_or_else(|| "—".to_owned()),
            upstream_branch: entry
                .sync
                .upstream_branch
                .clone()
                .unwrap_or_else(|| "—".to_owned()),
        }
    }

    #[must_use]
    pub(super) fn row_id(path_text: &str) -> Id {
        Id::new(("teamy-git-repo-activity", path_text))
    }
}
