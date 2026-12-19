use super::MatchedFolder;
use crate::domain::FolderPair;
use facet::Facet;
use std::iter::once;
use std::path::Path;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ReviewPairsReport {
    pub roots: FolderPair,
    pub pairs: Vec<MatchedFolder>,
    pub base_only: Vec<String>,
    pub head_only: Vec<String>,
}

impl ReviewPairsReport {
    pub fn filter(&mut self, query: &str) {
        self.pairs.retain(|pair| pair.matches(query));
        for items in [&mut self.base_only, &mut self.head_only] {
            items.retain(|name| MatchedFolder::matches_key(name, query));
        }
    }

    /// Resolve only an exact key from the observed choices.
    /// # Errors
    /// Rejects unlisted paths, including traversal and unmatched folders.
    pub fn resolve(&self, key: &str) -> eyre::Result<FolderPair> {
        let key = key.replace('\\', "/");
        let Some(value) = self
            .pairs
            .iter()
            .flat_map(|pair| once(&pair.name).chain(pair.source.iter()))
            .find(|candidate| **candidate == key)
        else {
            eyre::bail!(
                "No matching folder pair {key:?}. Choose a name or source path from review pairs."
            );
        };
        let path = |root: &str| {
            value
                .split('/')
                .fold(Path::new(root).to_owned(), |path, child| path.join(child))
                .display()
                .to_string()
        };
        Ok(FolderPair {
            base: path(&self.roots.base),
            head: path(&self.roots.head),
        })
    }
}
