use crate::domain::GitObjectId;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::git_review::GitReviewReader;
use std::path::Path;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewOpenRequest {
    pub repo_path: PathBuf,
    pub base: GitObjectId,
    pub merge_base: Option<GitObjectId>,
    pub head: GitObjectId,
    pub remote_url: Option<String>,
    pub pr_number: Option<u64>,
    pub session_id: Option<SessionId>,
    pub view_id: Option<ViewId>,
}

impl ReviewOpenRequest {
    /// Resolve names once. Only pinned IDs can reach the session store.
    ///
    /// # Errors
    /// Fails if a revision is empty, ambiguous or cannot resolve to a commit.
    pub fn from_revisions(
        repo: &Path,
        base: &str,
        head: &str,
        merge_base: Option<&str>,
    ) -> eyre::Result<Self> {
        let mut reader = None;
        let mut resolve = |name: &str, raw: &str| -> eyre::Result<GitObjectId> {
            let raw = raw.trim();
            eyre::ensure!(!raw.is_empty(), "Enter a {name} commit.");
            if let Ok(id) = GitObjectId::parse(raw) {
                return Ok(id);
            }
            let repo = match &reader {
                Some(reader) => reader,
                None => reader.insert(GitReviewReader::open(repo)?),
            };
            Ok(repo.resolve_revision(raw)?)
        };
        Ok(Self {
            repo_path: repo.to_owned(),
            base: resolve("base", base)?,
            head: resolve("head", head)?,
            merge_base: merge_base
                .map(|spec| resolve("merge base", spec))
                .transpose()?,
            remote_url: None,
            pr_number: None,
            session_id: None,
            view_id: None,
        })
    }
}
