use super::RepoRelativePath;

/// All words must occur in the path or its previous name, in any order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PathQuery {
    words: Vec<String>,
}

impl PathQuery {
    #[must_use]
    pub fn new(query: &str) -> Self {
        Self {
            words: query
                .split_whitespace()
                .map(|term| term.to_lowercase().replace('\\', "/"))
                .collect(),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    #[must_use]
    pub fn matches(&self, path: &RepoRelativePath, old: Option<&RepoRelativePath>) -> bool {
        if self.words.is_empty() {
            return true;
        }
        let name = path.as_str().to_lowercase();
        let previous = old.map(|value| value.as_str().to_lowercase());
        self.words
            .iter()
            .all(|word| name.contains(word) || previous.as_ref().is_some_and(|s| s.contains(word)))
    }
}
