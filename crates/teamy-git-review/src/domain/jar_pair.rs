use super::RepoRelativePath;
use eyre::Result;
use eyre::ensure;
use facet::Facet;
use std::path::Path;
use teamy_git_jar::JarCounts;
use teamy_git_jar::JarInventory;

/// The two paths are provenance only. Reopening a saved review always
/// reads the changed payloads from its private, pinned Git objects.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct JarPair {
    pub base: String,
    pub head: String,
    /// Matching folder name for reviews opened from a pair of patterns.
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub target: Option<String>,
    pub inventory: JarInventory,
    pub counts: JarCounts,
    /// A changed class with concrete evidence takes priority over ZIP headers.
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub initial_path: Option<RepoRelativePath>,
}

impl JarPair {
    pub(super) fn validate(&self) -> Result<()> {
        if let Some(name) = &self.target {
            ensure!(
                !name.is_empty()
                    && !matches!(name.as_str(), "." | "..")
                    && !name.contains(['/', '\\', '\0', '\r', '\n']),
                "Invalid JAR target name"
            );
        }
        let entries = &self.inventory;
        if let Some(path) = &self.initial_path {
            RepoRelativePath::parse(path.as_str())?;
        }
        for (path, side) in [(&self.base, &entries.base), (&self.head, &entries.head)] {
            ensure!(
                !path.trim().is_empty() && !path.contains(['\0', '\r', '\n']),
                "invalid JAR path"
            );
            ensure!(
                side.sha256.len() == 64 && side.sha256.bytes().all(|b| b.is_ascii_hexdigit()),
                "invalid JAR SHA-256"
            );
        }
        if let Some(path) = &entries.metadata_path {
            RepoRelativePath::parse(path)?;
            ensure!(
                path.starts_with("@archive") && path.ends_with("/ZIP metadata.txt"),
                "invalid ZIP metadata path"
            );
        }
        let shared = entries.unchanged.checked_add(entries.modified);
        ensure!(
            shared.and_then(|count| count.checked_add(entries.removed))
                == Some(entries.base.entries)
                && shared.and_then(|count| count.checked_add(entries.added))
                    == Some(entries.head.entries)
                && self.counts.archive_metadata == usize::from(entries.metadata_path.is_some())
                && entries
                    .added
                    .checked_add(entries.removed)
                    .and_then(|count| count.checked_add(entries.modified))
                    .and_then(|count| count.checked_add(self.counts.archive_metadata))
                    == Some(self.counts.total()),
            "JAR inventory does not match its change counts"
        );
        Ok(())
    }

    #[must_use]
    pub fn names(&self) -> (&str, &str) {
        fn name(path: &str) -> &str {
            Path::new(path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(path)
        }
        (name(&self.base), name(&self.head))
    }
}
