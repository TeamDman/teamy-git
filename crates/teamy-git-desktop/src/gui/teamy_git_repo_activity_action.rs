use crate::domain::SessionId;
use std::path::PathBuf;

/// User-triggered row or toolbar action emitted from the `Repos Activity` view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TeamyGitRepoActivityAction {
    OpenRepo(PathBuf),
    ResumeReview(SessionId),
    CopyPaths(Vec<String>),
    RevealInExplorer(PathBuf),
}
