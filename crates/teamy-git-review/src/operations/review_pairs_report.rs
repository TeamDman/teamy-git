use super::JarPaths;
use super::MatchedFolder;
use super::jar_pattern::JarPattern;
use crate::domain::FolderPair;
use facet::Facet;
use std::collections::BTreeSet;
use std::path::Path;
use std::path::PathBuf;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ReviewPairsReport {
    pub roots: FolderPair,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub jars: Option<JarPaths>,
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

    /// Return exact keys in request order. "All" deliberately selects only
    /// shared src directories, never a larger folder as a fallback.
    ///
    /// # Errors
    /// Returns an error for ambiguous, missing or duplicate selections.
    pub fn batch_keys(&self, pairs: &[String], all_sources: bool) -> eyre::Result<Vec<String>> {
        eyre::ensure!(self.jars.is_none(), "Choose --all-jars or JAR pair names.");
        eyre::ensure!(
            !all_sources || pairs.is_empty(),
            "Choose --all-sources or repeated --pair values."
        );
        let keys: Vec<String> = if all_sources {
            self.pairs
                .iter()
                .filter_map(|pair| pair.source.clone())
                .collect()
        } else {
            pairs.iter().map(|key| key.replace('\\', "/")).collect()
        };
        eyre::ensure!(
            keys.len() >= 2,
            "Choose at least two pairs. Use review folders for a single pair."
        );
        let mut seen = BTreeSet::new();
        for key in &keys {
            eyre::ensure!(seen.insert(key), "Duplicate folder pair {key:?}.");
            self.resolve(key)?;
        }
        Ok(keys)
    }

    /// Select all matched JARs, or at least two exact names in caller order.
    /// # Errors
    /// Rejects missing and duplicate keys before opening the first JAR.
    pub fn jar_keys(&self, pairs: &[String], all_jars: bool) -> eyre::Result<Vec<String>> {
        eyre::ensure!(self.jars.is_some(), "Match JARs first.");
        eyre::ensure!(
            !all_jars || pairs.is_empty(),
            "Choose --all-jars or repeated --pair values."
        );
        let keys = if all_jars {
            self.pairs
                .iter()
                .map(|pair| pair.name.clone())
                .collect::<Vec<_>>()
        } else {
            pairs.to_vec()
        };
        eyre::ensure!(
            keys.len() >= 2,
            "Choose at least two pairs. Use review jars for a single pair."
        );
        let mut seen = BTreeSet::new();
        for key in &keys {
            eyre::ensure!(seen.insert(key), "Duplicate JAR pair {key:?}.");
            self.require_jar(key)?;
        }
        Ok(keys)
    }

    /// # Errors
    /// Rejects names outside this list of matched JAR pairs.
    pub fn require_jar(&self, key: &str) -> eyre::Result<&JarPaths> {
        let files = self
            .jars
            .as_ref()
            .ok_or_else(|| eyre::eyre!("Match JARs first."))?;
        eyre::ensure!(
            self.pairs
                .binary_search_by(|p| p.name.as_str().cmp(key))
                .is_ok(),
            "No matching JAR pair {key:?}. Choose a folder name from review pairs --jars."
        );
        Ok(files)
    }

    /// Recheck every component below the roots before staging the files.
    pub(super) fn jar_inputs(&self, key: &str) -> eyre::Result<(PathBuf, PathBuf)> {
        let files = self.require_jar(key)?;
        let select = |root: &str, file| {
            JarPattern::selected(Path::new(root), file, key)?.ok_or_else(|| {
                eyre::eyre!("JAR pair {key:?} disappeared or became a link. Match JARs again.")
            })
        };
        Ok((
            select(&self.roots.base, &files.base)?,
            select(&self.roots.head, &files.head)?,
        ))
    }

    /// Resolve only an exact key from the observed choices.
    /// # Errors
    /// Rejects unlisted paths, including traversal and unmatched folders.
    pub fn resolve(&self, key: &str) -> eyre::Result<FolderPair> {
        eyre::ensure!(self.jars.is_none(), "Choose a JAR pair with review jars.");
        let key = key.replace('\\', "/");
        let Some(pair) = self
            .pairs
            .iter()
            .find(|pair| pair.name == key || pair.source.as_ref() == Some(&key))
        else {
            eyre::bail!(
                "No matching folder pair {key:?}. Choose a name or source path from review pairs."
            );
        };
        let path = |root: &str| {
            key.split('/')
                .fold(Path::new(root).to_owned(), |path, child| path.join(child))
                .display()
                .to_string()
        };
        Ok(FolderPair {
            base_git: pair.base_git.clone(),
            base: if pair.base_git.is_some() {
                self.roots.base.clone()
            } else {
                path(&self.roots.base)
            },
            head: path(&self.roots.head),
        })
    }
}
