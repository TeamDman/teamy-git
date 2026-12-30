use chrono::DateTime;
use chrono::Utc;
use facet::Facet;

/// Working-tree and index modification counts plus the newest dirty file timestamp.
#[derive(Clone, Debug, Default, PartialEq, Eq, Facet)]
pub struct RepoDirtySummary {
    /// Number of staged changes between `HEAD` and the index.
    pub staged_count: usize,
    /// Number of unstaged tracked modifications or deletions between the index and working tree.
    pub unstaged_count: usize,
    /// Number of untracked non-ignored files in the working tree.
    pub untracked_count: usize,
    /// True when any staged, unstaged, or untracked change is present.
    pub is_dirty: bool,
    /// Newest modification timestamp observed among dirty working-tree files.
    pub dirty_modified_at: Option<DateTime<Utc>>,
}

impl RepoDirtySummary {
    /// Total count of staged, unstaged, and untracked changes.
    #[must_use]
    pub const fn total_changes(&self) -> usize {
        self.staged_count + self.unstaged_count + self.untracked_count
    }

    /// Concise human-readable status summary for CLI and table cells.
    #[must_use]
    pub fn summary_label(&self) -> String {
        if !self.is_dirty {
            return "Clean".to_owned();
        }
        let mut parts = Vec::with_capacity(3);
        if self.staged_count > 0 {
            parts.push(format!("{} staged", self.staged_count));
        }
        if self.unstaged_count > 0 {
            parts.push(format!("{} unstaged", self.unstaged_count));
        }
        if self.untracked_count > 0 {
            parts.push(format!("{} untracked", self.untracked_count));
        }
        if parts.is_empty() {
            "Dirty".to_owned()
        } else {
            parts.join(", ")
        }
    }

    /// Coarse grouping label (`Dirty` or `Clean`).
    #[must_use]
    pub const fn category_label(&self) -> &'static str {
        if self.is_dirty { "Dirty" } else { "Clean" }
    }
}
