use crate::cli::output::CliOutput;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ReviewGithubOperation;
use crate::operations::ReviewGithubRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use teamy_cancellation::CancellationScope;
use teamy_git_github::GithubApi;
use teamy_git_github::PullRequestLink;
use tokio::task::spawn_blocking;

/// Pin a public GitHub pull request in an app-owned snapshot.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ReviewGithubArgs {
    /// URL or owner/repository#number.
    #[facet(args::named)]
    pub url: String,
    /// Show resolved commits without fetching Git objects or creating a session.
    #[facet(args::named, default)]
    pub inspect: bool,
    /// Optional ID for the new session.
    #[facet(args::named)]
    pub session: Option<String>,
    /// Optional ID for the new view.
    #[facet(args::named)]
    pub view: Option<String>,
}

impl ReviewGithubArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        let link = PullRequestLink::parse(&self.url)?;
        if self.inspect {
            eyre::ensure!(
                self.session.is_none() && self.view.is_none(),
                "--inspect cannot create a session or view"
            );
            let details = spawn_blocking(move || GithubApi::public()?.inspect(&link)).await??;
            return Ok(CliOutput::facet(details));
        }
        let request = ReviewGithubRequest {
            link,
            session_id: self.session.map(SessionId::parse).transpose()?,
            view_id: self.view.map(ViewId::parse).transpose()?,
        };
        let store = SessionStore::new(AppHome::resolve()?);
        let interrupt = Arc::new(AtomicBool::new(false));
        let signal = Arc::clone(&interrupt);
        let _listener = cancel.register_listener(move |_| signal.store(true, Ordering::Relaxed));
        let report =
            spawn_blocking(move || ReviewGithubOperation::execute(&store, request, &interrupt))
                .await??;
        Ok(CliOutput::facet(report))
    }
}
