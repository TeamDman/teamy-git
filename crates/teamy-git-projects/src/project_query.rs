use crate::SourceSelection;
use std::path::PathBuf;
use std::time::Duration;
use std::time::SystemTime;

/// An empty list of roots uses the published Teamy MFT index. Supplied
/// roots opt into direct read-only discovery, including new checkouts.
#[derive(Clone, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent conjunctive status filters mirror the locator CLI"
)]
pub struct ProjectQuery {
    pub roots: Vec<PathBuf>,
    pub selection: SourceSelection,
    pub names: Vec<String>,
    pub authors: Vec<String>,
    pub urls: Vec<String>,
    pub activity_cutoff: Option<SystemTime>,
    pub inspect_status: bool,
    pub dirty: bool,
    pub ahead: bool,
    pub ahead_or_dirty: bool,
    pub no_upstream: bool,
    pub max_in_flight: usize,
    pub author_min_commits: usize,
    pub author_scan_budget: Duration,
    pub author_scan_chunk_size: usize,
}

impl ProjectQuery {
    /// # Errors
    /// Rejects unknown units or a duration outside the system clock range.
    pub fn within(&mut self, value: &str) -> eyre::Result<()> {
        let duration = humantime::parse_duration(value)?;
        self.activity_cutoff = Some(
            SystemTime::now()
                .checked_sub(duration)
                .ok_or_else(|| eyre::eyre!("activity duration exceeds system range"))?,
        );
        Ok(())
    }
    #[must_use]
    pub fn new(selection: SourceSelection) -> Self {
        Self {
            roots: Vec::new(),
            selection,
            names: Vec::new(),
            authors: Vec::new(),
            urls: Vec::new(),
            activity_cutoff: None,
            inspect_status: false,
            dirty: false,
            ahead: false,
            ahead_or_dirty: false,
            no_upstream: false,
            max_in_flight: 16,
            author_min_commits: 1,
            author_scan_budget: Duration::ZERO,
            author_scan_chunk_size: 64,
        }
    }

    #[must_use]
    pub fn name_matches(&self, name: &str) -> bool {
        let normalize = |text: &str| text.replace('-', "_").to_lowercase();
        let name = normalize(name);
        self.names
            .iter()
            .map(|n| n.trim())
            .any(|needle| !needle.is_empty() && name.contains(&normalize(needle)))
    }
}
