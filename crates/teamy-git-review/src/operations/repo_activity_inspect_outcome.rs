use super::RepoActivityEntry;

/// Internal classification for one candidate repository inspection pass.
#[derive(Debug)]
pub(super) enum RepoActivityInspectOutcome {
    Matched(Box<RepoActivityEntry>),
    FilteredOut,
    Skipped,
}
