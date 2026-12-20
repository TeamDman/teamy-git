use super::ReviewPairsOperation;
use crate::domain::RepoRelativePath;
use eyre::Result;
use eyre::ensure;
use eyre::eyre;
use facet::Facet;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;
use std::path::absolute;

/// Exact, validated paths below the matching child directory on each side.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct JarPaths {
    pub base: RepoRelativePath,
    pub head: RepoRelativePath,
}

/// A single directory placeholder. No recursive search or filename globbing.
#[derive(Debug)]
pub(super) struct JarPattern {
    pub root: PathBuf,
    pub file: RepoRelativePath,
}

impl JarPattern {
    /// Recognize a sample Gradle or Maven artifact. Keep the complete suffix
    /// literal. Only the directory directly containing build/ or target/ varies.
    pub fn version(path: &Path) -> Option<&Path> {
        if path.to_str()?.contains('*') || !path.extension()?.eq_ignore_ascii_case("jar") {
            return None;
        }
        let parent = path.parent()?;
        let version = if parent.ends_with("build/libs") {
            parent.parent()?.parent()?
        } else if parent.ends_with("target") {
            parent.parent()?
        } else {
            return None;
        };
        version.file_name()?;
        Some(version)
    }

    pub fn sibling(path: &Path) -> Option<(&OsStr, PathBuf)> {
        let version = Self::version(path)?;
        let pattern = version
            .parent()?
            .join("*")
            .join(path.strip_prefix(version).ok()?);
        Some((version.file_name()?, pattern))
    }

    pub fn parse(path: &Path) -> Result<Self> {
        let mut parts = path.components();
        let mut root = PathBuf::new();
        loop {
            let part = parts.next().ok_or_else(|| {
                eyre!("Use one * folder in each JAR path, for example builds/*/libs/app.jar")
            })?;
            if part.as_os_str() == "*" {
                break;
            }
            ensure!(
                !part.as_os_str().to_string_lossy().contains('*'),
                "Use * as one complete folder name in each JAR path."
            );
            root.push(part);
        }
        if root.as_os_str().is_empty() {
            root.push(".");
        }
        let mut suffix = Vec::new();
        for part in parts {
            let Component::Normal(value) = part else {
                eyre::bail!("Use a relative path below the * folder without ..");
            };
            suffix.push(Self::child(value)?);
        }
        let file = RepoRelativePath::parse(suffix.join("/"))?;
        ensure!(
            file.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("jar")),
            "Supply an exact .jar filename below the * folder."
        );
        Ok(Self {
            root: absolute(root)?,
            file,
        })
    }

    fn child(name: &OsStr) -> Result<&str> {
        let part = name
            .to_str()
            .ok_or_else(|| eyre!("JAR path is not UTF-8"))?;
        ensure!(
            !part.is_empty()
                && !part.eq_ignore_ascii_case(".git")
                && !part.contains(['*', '?', ':', '/', '\\', '\0', '\r', '\n'])
                && !part.ends_with([' ', '.']),
            "Choose literal JAR paths below a single * folder. Invalid component {part:?}"
        );
        Ok(part)
    }

    pub fn names(&self) -> Result<BTreeSet<String>> {
        let mut matches = BTreeSet::new();
        for key in ReviewPairsOperation::names(&self.root)? {
            if Self::selected(&self.root, &self.file, &key)?.is_some() {
                matches.insert(key);
            }
        }
        Ok(matches)
    }

    pub fn selected(root: &Path, file: &RepoRelativePath, key: &str) -> Result<Option<PathBuf>> {
        let mut path = root.join(Self::child(OsStr::new(key))?);
        for part in file.as_str().split('/') {
            if !ReviewPairsOperation::directory(&path)? {
                return Ok(None);
            }
            path.push(Self::child(OsStr::new(part))?);
        }
        Ok(ReviewPairsOperation::regular_file(&path)?.then_some(path))
    }
}
