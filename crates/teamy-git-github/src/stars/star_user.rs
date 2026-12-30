use eyre::ensure;
use facet::Facet;
use std::fmt;

/// A public GitHub login. Case aliases resolve to one catalog.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Facet)]
#[facet(transparent)]
pub struct StarUser(String);

impl StarUser {
    /// # Errors
    /// Only a login is accepted. URLs and credentials are never interpreted.
    pub fn parse(login: &str) -> eyre::Result<Self> {
        ensure!(
            (1..=39).contains(&login.len())
                && login.bytes().any(|b| b.is_ascii_alphanumeric())
                && login
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
            "Expected a GitHub username of up to 39 letters, digits, hyphens or underscores"
        );
        Ok(Self(login.to_ascii_lowercase()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for StarUser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
