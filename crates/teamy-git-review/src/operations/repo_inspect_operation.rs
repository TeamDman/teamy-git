use super::CommitSummary;
use super::RepoInspectReport;
use crate::domain::GitObjectId;
use crate::git_review::GitReviewReader;
use gix::ObjectId;
use gix::bstr::ByteSlice;
use std::path::Path;

#[derive(Debug)]
pub struct RepoInspectOperation;

impl RepoInspectOperation {
    pub const PAGE_SIZE: usize = 25;

    /// Return one page of first-parent history from a local revision. Use
    /// full reference names to disambiguate identically named tags and branches.
    ///
    /// # Errors
    /// Returns missing repository, invalid reference and object read errors.
    pub fn execute(path: &Path, from: &str, limit: usize) -> eyre::Result<RepoInspectReport> {
        eyre::ensure!(limit > 0, "The history page needs at least one commit");
        let reader = GitReviewReader::open(path)?;
        let repo = reader.repository();
        let branch = repo.head_name()?.map(|name| name.shorten().to_string());
        let mut references = Vec::new();
        for reference in repo.references()?.all()? {
            let reference = reference?;
            let name = reference.name().as_bstr().to_str()?;
            if name.starts_with("refs/heads/")
                || name.starts_with("refs/remotes/")
                || name.starts_with("refs/tags/")
            {
                references.push(name.to_owned());
            }
        }
        references.sort();
        let mut commits = Vec::new();
        let mut next = Some(reader.resolve_revision(from)?);
        let shallow = repo.shallow_commits()?;
        while let Some(id) = next.take() {
            let oid = ObjectId::from_hex(id.as_str().as_bytes())?;
            let commit = repo.find_object(oid)?.try_into_commit()?;
            let subject = commit
                .message_raw()?
                .to_str_lossy()
                .lines()
                .next()
                .unwrap_or_default()
                .to_owned();
            commits.push(CommitSummary {
                id,
                subject,
                author: commit.author()?.name.to_str_lossy().into_owned(),
                committed_at: commit.time()?.seconds,
            });
            if shallow
                .as_ref()
                .is_some_and(|boundary| boundary.binary_search(&oid).is_ok())
            {
                break;
            }
            next = commit
                .parent_ids()
                .next()
                .map(|parent| GitObjectId::parse(parent.to_string()))
                .transpose()?;
            if commits.len() == limit {
                break;
            }
        }
        Ok(RepoInspectReport {
            repo_path: reader.repo_path().display().to_string(),
            branch,
            references,
            commits,
            next,
        })
    }
}
