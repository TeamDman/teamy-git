use crate::GithubRepository;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequestLink {
    pub repository: GithubRepository,
    pub number: u64,
}

impl PullRequestLink {
    /// Accept a copied PR or Files changed URL, including line fragments, or owner/repo#number.
    ///
    /// # Errors
    /// Rejects non-GitHub URLs, invalid repository names and nonpositive numbers.
    pub fn parse(value: &str) -> eyre::Result<Self> {
        let value = value.trim();
        let invalid = || eyre::eyre!("Enter a public pull request URL or owner/repository#number.");
        let (repo, number) = if let Some((repo, tail)) = value.split_once("/pull/") {
            let tail = tail
                .split(['?', '#'])
                .next()
                .ok_or_else(invalid)?
                .trim_end_matches('/');
            if let Some((number, view)) = tail.split_once('/') {
                eyre::ensure!(
                    matches!(view, "files" | "commits" | "checks" | "changes"),
                    "Open the PR overview or Files changed link."
                );
                (repo, number)
            } else {
                (repo, tail)
            }
        } else {
            value.rsplit_once('#').ok_or_else(invalid)?
        };
        eyre::ensure!(
            number.bytes().all(|b| b.is_ascii_digit()),
            "The pull request number must be a positive integer."
        );
        let number = number
            .parse::<u64>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(invalid)?;
        Ok(Self {
            repository: GithubRepository::parse(repo)?,
            number,
        })
    }
    #[must_use]
    pub fn url(&self) -> String {
        format!("{}/pull/{}", self.repository.url(), self.number)
    }
}

#[test]
fn recognizes_pasted_github_links() {
    let link = PullRequestLink::parse("TeamDman/teamy-docs#4").unwrap();
    for suffix in [
        "",
        "/",
        "/files",
        "/commits",
        "?w=1",
        "/files#diff-some-hash",
    ] {
        assert_eq!(
            PullRequestLink::parse(&format!(
                " https://github.com/TeamDman/teamy-docs/pull/4{suffix} "
            ))
            .unwrap(),
            link
        );
    }
    assert_eq!(
        link.repository,
        GithubRepository::parse("git@github.com:TeamDman/teamy-docs.git").unwrap()
    );
    assert_eq!(link.url(), "https://github.com/TeamDman/teamy-docs/pull/4");
}

#[test]
fn rejects_arbitrary_hosts_and_paths() {
    for bad in [
        "",
        "a/b#0",
        "a/b#-1",
        "a/b#+2",
        "a/b#",
        "a/b#1/2",
        "https://github.com/a/b/pull/1/../../x",
        "https://api.github.com/a/b/pull/1",
        "https://github.com@invalid.example/a/b/pull/1",
        "http://github.com/a/b/pull/1",
        "file:///a/b/pull/2",
        "a/..#3",
        "../b#3",
        "a/b%2F..#1",
        "a/b?secret#1",
        "a/b\\c#1",
        "a/b/c#3",
    ] {
        assert!(PullRequestLink::parse(bad).is_err(), "{bad}");
    }
}
