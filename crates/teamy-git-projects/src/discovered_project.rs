use chrono::DateTime;
use chrono::SecondsFormat;
use chrono::Utc;
use facet::Facet;
use std::time::Duration;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

#[derive(Facet, Debug, Clone, PartialEq, Eq, Default)]
pub struct DiscoveredProject {
    /// The on-disk path for this specific discovered project entry.
    pub path_on_disk: String,
    /// Project names gathered from directory names or package metadata.
    pub names: Vec<String>,
    /// Source repository or file URIs associated with this entry.
    pub outlinks: Vec<String>,
    /// Authors gathered from repository history or package metadata.
    pub authors: Vec<String>,
    /// The newest discovered branch activity as an RFC 3339 timestamp.
    pub last_activity_on: Option<String>,
    /// The newest discovered branch activity relative to when the command ran.
    pub last_activity_ago: Option<String>,
    /// Whether tracked changes, staged changes, or untracked non-ignored files were found.
    pub is_dirty: Option<bool>,
    /// Explanation for why `is_dirty` is true, or `null` if clean or unknown.
    pub dirty_reason: Option<String>,
    /// Whether any local commit is not reachable from any remote ref.
    pub is_ahead: Option<bool>,
    /// Explanation for why `is_ahead` is true, or `null` if not ahead or unknown.
    pub ahead_reason: Option<String>,
}
impl DiscoveredProject {
    pub(crate) fn set_activity(&mut self, seconds: i64, now: SystemTime) -> Option<SystemTime> {
        // Do not call format_rfc3339_seconds on out-of-range Git timestamps.
        let stamp = DateTime::<Utc>::from_timestamp(seconds, 0)?;
        let activity = UNIX_EPOCH.checked_add(Duration::from_secs(seconds.try_into().ok()?))?;
        self.last_activity_on = Some(stamp.to_rfc3339_opts(SecondsFormat::Secs, true));
        let relative = |d: Duration| humantime::format_duration(Duration::from_secs(d.as_secs()));
        self.last_activity_ago = Some(match now.duration_since(activity) {
            Ok(d) => format!("{} ago", relative(d)),
            Err(e) => format!("in {}", relative(e.duration())),
        });
        Some(activity)
    }

    pub(crate) fn add_url(&mut self, value: &str, repository: bool, hints: &mut Vec<String>) {
        let value = value.trim();
        // Remote and manifest URLs can contain access tokens. Don't expose
        // credentials, URL parameters or fragments in catalogue output.
        if value.is_empty() || value.contains(['?', '#']) || value.chars().any(char::is_control) {
            return;
        }
        if let Some((scheme, rest)) = value.split_once("://") {
            let authority = rest.split('/').next().unwrap_or_default();
            if authority.contains('@')
                && !(scheme == "ssh"
                    && authority.starts_with("git@")
                    && authority.matches('@').count() == 1)
            {
                return;
            }
        } else if value.contains('@') && !value.starts_with("git@") {
            return;
        }
        self.outlinks.push(value.into());
        if repository {
            hints.push(value.into());
        }
    }

    pub(crate) fn sort_and_deduplicate(&mut self) {
        for values in [&mut self.names, &mut self.outlinks, &mut self.authors] {
            values.sort();
            values.dedup();
        }
    }
}
