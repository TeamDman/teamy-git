use super::ReviewGithubRequest;
use super::ReviewOpenOperation;
use super::ReviewOpenReport;
use super::ReviewOpenRequest;
use crate::domain::GitObjectId;
use crate::store::SessionStore;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use teamy_git_github::GithubApi;

#[derive(Debug)]
pub struct ReviewGithubOperation;

impl ReviewGithubOperation {
    /// Fetch only the commits in this PR comparison into the application home.
    /// This blocking operation must run on a worker thread.
    ///
    /// # Errors
    /// Rejects unavailable public PRs, incomplete snapshots and failed session writes.
    pub fn execute(
        store: &SessionStore,
        request: ReviewGithubRequest,
        interrupt: &AtomicBool,
    ) -> eyre::Result<ReviewOpenReport> {
        if let Some(id) = &request.session_id {
            eyre::ensure!(
                !store.session_file_path(id).try_exists()?,
                "Session {id} already exists."
            );
        }
        let check = || -> eyre::Result<()> {
            eyre::ensure!(
                !interrupt.load(Ordering::Relaxed),
                "GitHub import cancelled."
            );
            Ok(())
        };
        check()?;
        let details = GithubApi::public()?.inspect(&request.link)?;
        check()?;
        let snapshot = details.fetch(&store.app_home().join("pulls"), interrupt)?;
        check()?;
        let report = ReviewOpenOperation::execute(
            store,
            ReviewOpenRequest {
                repo_path: snapshot.path().to_owned(),
                base: GitObjectId::parse(details.pull.base.sha)?,
                head: GitObjectId::parse(details.pull.head.sha)?,
                merge_base: Some(GitObjectId::parse(details.merge_base)?),
                remote_url: Some(request.link.repository.url()),
                pr_number: Some(request.link.number),
                session_id: request.session_id,
                view_id: request.view_id,
            },
        )?;
        let _saved = snapshot.keep();
        Ok(report)
    }
}
