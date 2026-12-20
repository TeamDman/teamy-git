use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_git_github::GithubApi;
use teamy_git_github::GithubRepository;
use tokio::task::spawn_blocking;

/// List open GitHub pull requests for a public owner/repository.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct RepoPullsArgs {
    /// GitHub repository URL, pull request list URL or owner/repository.
    #[facet(args::named)]
    pub repo: String,
    /// Page of up to 30 open pull requests, starting at 1.
    #[facet(args::named)]
    pub page: Option<u32>,
}

impl RepoPullsArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let repo = GithubRepository::parse_pull_list(&self.repo)?;
        let pulls =
            spawn_blocking(move || GithubApi::public()?.list(&repo, self.page.unwrap_or(1)))
                .await??;
        Ok(CliOutput::facet(pulls))
    }
}
