use std::fmt;

/// A validated github.com repository name, never an arbitrary server URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubRepository(String);

impl GithubRepository {
    /// # Errors
    /// Requires a GitHub repository URL or owner/repository pair.
    pub fn parse(value: &str) -> eyre::Result<Self> {
        let raw = value.trim().trim_end_matches('/');
        let path = raw
            .strip_prefix("https://github.com/")
            .or_else(|| raw.strip_prefix("git@github.com:"))
            .unwrap_or(raw);
        let path = path.strip_suffix(".git").unwrap_or(path);
        let invalid = || {
            eyre::eyre!(
                "Enter owner/repository or a public https://github.com/owner/repository URL."
            )
        };
        let (owner, repository) = path.split_once('/').ok_or_else(invalid)?;
        if owner.is_empty()
            || owner.len() > 100
            || owner.starts_with('-')
            || owner.ends_with('-')
            || !owner
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || matches!(repository, "" | "." | "..")
            || repository.len() > 100
            || !repository
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'))
        {
            return Err(invalid());
        }
        Ok(Self(path.to_owned()))
    }

    /// Accept a repository or the address of its pull request list.
    /// Web filters belong to the browser. The picker lists open PRs.
    ///
    /// # Errors
    /// Rejects other GitHub pages, arbitrary hosts and invalid repository names.
    pub fn parse_pull_list(value: &str) -> eyre::Result<Self> {
        let value = value.trim();
        if let Some(url) = value.strip_prefix("https://github.com/") {
            let path = url
                .split(['?', '#'])
                .next()
                .unwrap_or_default()
                .trim_end_matches('/');
            if let Some(pair) = path.strip_suffix("/pulls")
                && pair.contains('/')
            {
                return Self::parse(&format!("https://github.com/{pair}"));
            }
        }
        Self::parse(value)
    }

    #[must_use]
    pub fn url(&self) -> String {
        format!("https://github.com/{}", self.0)
    }
}

impl fmt::Display for GithubRepository {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[test]
fn parses_github_pull_list_addresses_without_changing_repository_or_pr_validation() {
    let expected = GithubRepository::parse("TeamDman/teamy-docs").unwrap();
    for suffix in ["", "/pulls", "/pulls/", "/pulls?q=is%3Apr#anchor"] {
        let url = format!("https://github.com/TeamDman/teamy-docs{suffix}");
        assert_eq!(GithubRepository::parse_pull_list(&url).unwrap(), expected);
    }
    assert_eq!(
        GithubRepository::parse_pull_list("https://github.com/a/pulls")
            .unwrap()
            .to_string(),
        "a/pulls"
    );
    for bad in [
        "https://github.com@bad.test/a/b/pulls",
        "https://github.com/a/b/pulls/1",
        "https://github.com/a/b/issues",
        "a/b/pulls",
        "https://github.com/a/b/pulls/../x",
    ] {
        assert!(GithubRepository::parse_pull_list(bad).is_err(), "{bad}");
    }
}
