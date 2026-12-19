use crate::domain::FolderRevision;
use facet::Facet;

/// Keys for the two supported scopes of an immediate child. Selecting the
/// shared source root avoids taking a snapshot of generated build output.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct MatchedFolder {
    pub name: String,
    pub source: Option<String>,
    /// Local tag and exact commit for a tagged comparison.
    #[facet(default, skip_serializing_if=Option::is_none)]
    pub base_git: Option<FolderRevision>,
}

impl MatchedFolder {
    #[must_use]
    pub fn matches(&self, query: &str) -> bool {
        let key = self.source.as_deref().unwrap_or(&self.name);
        if let Some(pin) = &self.base_git
            && !query.is_empty()
        {
            return Self::matches_key(&format!("{key} {} {}", pin.revision, pin.commit), query);
        }
        Self::matches_key(key, query)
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
