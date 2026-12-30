use crate::domain::ActivityWindow;
use std::path::PathBuf;

/// Validated domain request for discovering and inspecting recent activity across local Git repos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReposActivityRequest {
    /// Timeframe cutoff for activity and recent commit counts; `None` inspects all discovered repos.
    pub window: Option<ActivityWindow>,
    /// Keep only repositories with staged, unstaged, or untracked working-tree changes.
    pub dirty_only: bool,
    /// Keep only repositories ahead of upstream or lacking upstream tracking.
    pub unpushed_only: bool,
    /// Explicit root directories to scan instead of machine-wide MFT discovery.
    pub roots: Vec<PathBuf>,
    /// Optional drive letter pattern passed to `teamy-mft` during indexed discovery.
    pub drive: Option<String>,
    /// Optional maximum number of repositories returned after sorting newest-first.
    pub limit: Option<usize>,
    /// Maximum concurrent repository inspection workers (clamped to `1..=64`).
    pub max_in_flight: usize,
}

impl Default for ReposActivityRequest {
    fn default() -> Self {
        Self {
            window: Some(ActivityWindow::default()),
            dirty_only: false,
            unpushed_only: false,
            roots: Vec::new(),
            drive: None,
            limit: None,
            max_in_flight: 16,
        }
    }
}
