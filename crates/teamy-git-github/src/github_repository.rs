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
