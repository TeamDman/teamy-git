use crate::GithubRepository;
use crate::PullDetails;
use crate::PullRequestLink;
use crate::PullSummary;
use crate::comparison::Comparison;
use eyre::WrapErr;
use facet::Facet;
use reqwest::StatusCode;
use reqwest::blocking::Client;
use reqwest::header::ACCEPT;
use reqwest::redirect::Policy;
use std::io::Read;
use std::time::Duration;

pub(crate) const USER_AGENT: &str = concat!("Teamy-Git/", env!("CARGO_PKG_VERSION"));
pub(crate) const API_VERSION: &str = "2022-11-28";
pub(crate) const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

/// Only constructed in a blocking worker after an explicit network action.
#[derive(Debug)]
pub struct GithubApi(Client);

impl GithubApi {
    pub const PAGE_SIZE: usize = 30;
    /// # Errors
    /// Propagates HTTP client initialization failures.
    pub fn public() -> eyre::Result<Self> {
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .redirect(Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .build()?;
        Ok(Self(client))
    }

    /// # Errors
    /// Rejects invalid pages and public API failures.
    pub fn list(&self, repository: &GithubRepository, page: u32) -> eyre::Result<Vec<PullSummary>> {
        eyre::ensure!(page > 0, "Pull request pages start at 1.");
        self.get(
            repository,
            &format!("pulls?state=open&per_page={}&page={page}", Self::PAGE_SIZE),
        )
    }

    /// # Errors
    /// Rejects inconsistent GitHub responses and invalid Git object names.
    pub fn inspect(&self, link: &PullRequestLink) -> eyre::Result<PullDetails> {
        eyre::ensure!(link.number > 0, "The pull request number must be positive.");
        let pull: PullSummary = self.get(&link.repository, &format!("pulls/{}", link.number))?;
        eyre::ensure!(
            pull.number == link.number,
            "GitHub returned a different pull request."
        );
        let base = Self::commit(&pull.base.sha)?;
        let head = Self::commit(&pull.head.sha)?;
        // Ask for the merge base of the pinned IDs. A branch may advance between requests.
        let comparison: Comparison = self.get(
            &link.repository,
            &format!("compare/{base}...{head}?per_page=1"),
        )?;
        eyre::ensure!(
            comparison.base_commit.sha == base,
            "GitHub returned an inconsistent comparison."
        );
        Self::commit(&comparison.merge_base_commit.sha)?;
        Ok(PullDetails {
            url: link.url(),
            pull,
            merge_base: comparison.merge_base_commit.sha,
        })
    }

    fn commit(sha: &str) -> eyre::Result<&str> {
        eyre::ensure!(
            sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()),
            "GitHub did not return a complete SHA-1 commit ID."
        );
        Ok(sha)
    }

    fn get<T: Facet<'static>>(&self, repo: &GithubRepository, endpoint: &str) -> eyre::Result<T> {
        const MAX_BYTES: u64 = 16 * 1024 * 1024;
        let response = self
            .0
            .get(format!("https://api.github.com/repos/{repo}/{endpoint}"))
            .header(ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", API_VERSION)
            .send()
            .wrap_err("Could not reach the public GitHub API")?;
        match response.status() {
            StatusCode::OK => {}
            StatusCode::NOT_FOUND => {
                eyre::bail!(
                    "No public result for {repo}. Check the repository name and pull request number."
                );
            }
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
                eyre::bail!(
                    "GitHub declined the public request for {repo}. The anonymous rate limit may have been reached."
                );
            }
            code if code.is_redirection() => {
                eyre::bail!("GitHub redirected {repo}. Use the current repository URL.");
            }
            code => {
                eyre::bail!("GitHub returned {code} for {repo}.");
            }
        }
        let mut bytes = Vec::new();
        response.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        eyre::ensure!(
            bytes.len() as u64 <= MAX_BYTES,
            "GitHub returned more than 16 MiB of metadata."
        );
        facet_json::from_slice(&bytes)
            .map_err(|error| eyre::eyre!("Could not read the GitHub response for {repo}: {error}"))
    }
}

#[test]
fn metadata_ignores_unneeded_pull_request_fields() {
    let pull: PullSummary = facet_json::from_str(
        r#"{
        "id":555,"number":4,"title":"Review the guide","state":"open","user":null,
        "body":"never display this text",
        "base":{"sha":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","label":"owner:main","ref":"main"},
        "head":{"sha":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","label":"owner:docs","repo":null}
    }"#,
    )
    .unwrap();
    assert_eq!(pull.number, 4);
    assert_eq!(pull.head.label, "owner:docs");
    assert!(!pull.draft);
    GithubApi::commit(&pull.base.sha).unwrap();
    for invalid in [
        "main",
        "abcd",
        "000000000000000000000000000000000000000z",
        "/path",
        "a...b",
    ] {
        let error = GithubApi::commit(invalid).unwrap_err();
        assert!(error.to_string().contains("SHA-1"));
    }
}
