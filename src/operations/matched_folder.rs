use facet::Facet;

/// Keys for the two supported scopes of an immediate child. Selecting the
/// shared source root avoids taking a snapshot of generated build output.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct MatchedFolder {
    pub name: String,
    pub source: Option<String>,
}

impl MatchedFolder {
    #[must_use]
    pub fn matches(&self, query: &str) -> bool {
        Self::matches_key(self.source.as_deref().unwrap_or(&self.name), query)
    }

    pub(super) fn matches_key(key: &str, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        let key = key.to_lowercase();
        query
            .split_whitespace()
            .all(|word| key.contains(&word.to_lowercase().replace('\\', "/")))
    }
}
