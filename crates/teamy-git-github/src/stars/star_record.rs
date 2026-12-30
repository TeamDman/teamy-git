use super::StarTime;
use eyre::ensure;
use facet::Facet;
use std::cmp::Reverse;

/// Metadata from a visible public repository. Its numeric id survives renames.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
#[facet(deny_unknown_fields)]
pub struct StarRecord {
    pub id: u64,
    pub full_name: String,
    pub url: String,
    pub description: Option<String>,
    pub language: Option<String>,
    pub topics: Vec<String>,
    pub starred_at: StarTime,
    pub observed_at: StarTime,
}

impl StarRecord {
    pub(super) fn validate(&self) -> eyre::Result<()> {
        let valid = self.full_name.split_once('/').is_some_and(|(owner, name)| {
            !owner.is_empty()
                && owner.len() <= 100
                && owner
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                && !matches!(name, "" | "." | "..")
                && name.len() <= 100
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
        });
        ensure!(
            self.id > 0 && valid && self.url == format!("https://github.com/{}", self.full_name),
            "Inconsistent GitHub repository identity or URL"
        );
        ensure!(
            self.description
                .as_ref()
                .is_none_or(|s| s.len() <= 16 * 1024)
                && self.language.as_ref().is_none_or(|s| s.len() <= 256)
                && self.topics.len() <= 100
                && self.topics.iter().all(|topic| topic.len() <= 256),
            "Repository metadata exceeds limits"
        );
        Ok(())
    }

    pub(super) fn sort_key(&self) -> (Reverse<StarTime>, u64) {
        (Reverse(self.starred_at), self.id)
    }
}
